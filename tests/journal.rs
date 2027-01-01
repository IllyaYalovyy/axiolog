use axiolog::{Filter, Journal};
use chrono::NaiveDate;
use std::fs;

#[test]
fn completing_an_older_task_survives_a_rebuild() -> anyhow::Result<()> {
    let root = tempfile::tempdir()?;
    let day = NaiveDate::from_ymd_opt(2026, 12, 30).unwrap();
    let today = day.succ_opt().unwrap();
    let mut journal = Journal::open(root.path())?;
    journal.append(
        day,
        "Juniper meeting\n  - [ ] Review costs scheduled:: 2026-12-31",
    )?;
    let tasks = journal.rows(Filter::Today, "", today)?;
    assert_eq!(tasks.len(), 1);
    assert_eq!(tasks[0].context, "Juniper meeting");
    journal.toggle_on(&tasks[0], today)?;
    drop(journal);
    let journal = Journal::open(root.path())?;
    assert_eq!(journal.rows(Filter::Today, "", today)?, vec![]);
    assert_eq!(journal.rows(Filter::Done, "juniper costs", today)?.len(), 1);
    let saved = fs::read_to_string(root.path().join("journal/2026-12-30.md"))?;
    assert!(saved.starts_with("# December 30, 2026\n\n## "));
    assert!(saved.ends_with(
        "\n\nJuniper meeting\n  - [x] Review costs scheduled:: 2026-12-31 completed:: 2026-12-31\n"
    ));
    Ok(())
}

#[test]
fn edits_are_local_and_reject_stale_rows() -> anyhow::Result<()> {
    let root = tempfile::tempdir()?;
    let day = NaiveDate::from_ymd_opt(2026, 5, 1).unwrap();
    let path = root.path().join("journal/2026-05-01.md");
    fs::create_dir(root.path().join("journal"))?;
    let original = "# Heading\r\n- Café\r\n  - [ ] send résumé\r\n    property:: value\r\n\r\n```md\r\n- [ ] example\r\n```";
    fs::write(&path, original)?;
    let mut journal = Journal::open(root.path())?;
    let tasks = journal.rows(Filter::Open, "cafe rés", day)?;
    assert_eq!(tasks.len(), 1);
    journal.toggle_on(&tasks[0], day)?;
    assert_eq!(
        fs::read_to_string(&path)?,
        original.replacen(
            "[ ] send résumé",
            "[x] send résumé completed:: 2026-05-01",
            1
        )
    );
    let task = &journal.rows(Filter::Done, "", day)?[0];
    fs::write(&path, "external edit")?;
    assert!(journal.toggle(task).is_err());
    assert_eq!(fs::read_to_string(path)?, "external edit");
    Ok(())
}

#[test]
fn schedule_and_deadline_are_distinct_and_search_accepts_punctuation() -> anyhow::Result<()> {
    let temp = tempfile::tempdir()?;
    let mut journal = Journal::open(temp.path())?;
    let date = NaiveDate::from_ymd_opt(2026, 5, 1).unwrap();
    journal.append(date, "[ ] Call Jane due:: 2026-04-30")?;
    journal.append(date, "[ ] Call Alex scheduled:: 2026-05-06")?;
    journal.append(date, "Call notes")?;
    assert_eq!(journal.rows(Filter::Overdue, "call", date)?.len(), 1);
    assert_eq!(journal.rows(Filter::Upcoming, "call", date)?.len(), 1);
    assert_eq!(journal.rows(Filter::Journal, "call", date)?.len(), 3);
    let first = journal.rows(Filter::Journal, "", date)?.remove(0);
    journal.edit(&first, "[ ] Call Pat scheduled:: 2026-05-01")?;
    assert_eq!(journal.rows(Filter::Today, "pat", date)?.len(), 1);
    assert_eq!(journal.rows(Filter::Open, "Call \"Alex*(", date)?.len(), 1);
    Ok(())
}

#[test]
fn scrolling_keeps_siblings_together_and_refresh_respects_deleted_days() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let mut journal = Journal::open(dir.path())?;
    assert!(Journal::open(dir.path()).is_err());
    let day = NaiveDate::from_ymd_opt(2026, 12, 30).unwrap();
    let path = dir.path().join("journal/2026-12-30.md");
    fs::write(&path, "- Older\n- Parent\n  - Child\n  - [ ] More\n")?;
    journal.refresh()?;
    let page = journal.page(Filter::Journal, "", day, 1, 2)?;
    assert_eq!(page[0].title(), "Child");
    assert_eq!(page[1].title(), "More");
    fs::remove_file(path)?;
    journal.refresh()?;
    assert_eq!(journal.rows(Filter::Journal, "", day)?, vec![]);
    assert!(journal.toggle(&page[1]).is_err());
    Ok(())
}

#[test]
fn capture_writes_sections_and_searches_across_paragraphs() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let day = NaiveDate::from_ymd_opt(2026, 4, 1).unwrap();
    let mut book = Journal::open(dir.path())?;
    book.append(day, "A thought\n\nMore detail")?;
    book.append(
        day,
        "## Juniper\n\nPlan\n\n### Decision\n\nKeep backups.\n- [ ] Check costs",
    )?;
    let data = fs::read_to_string(dir.path().join("journal/2026-04-01.md"))?;
    assert!(data.contains("\n\nA thought\n\nMore detail\n"));
    assert!(data.contains(" — Juniper\n\nPlan"));
    assert_eq!(data.matches("\n## ").count(), 2);
    assert_eq!(book.rows(Filter::Journal, "thought detail", day)?.len(), 1);
    assert_eq!(
        book.rows(Filter::Journal, "Juniper backups costs", day)?
            .len(),
        1
    );
    assert_eq!(book.rows(Filter::Journal, "thought costs", day)?.len(), 0);
    let tasks = book.rows(Filter::Open, "Juniper costs", day)?;
    assert_eq!(tasks[0].context, "Juniper › Decision");
    book.toggle_on(&tasks[0], day)?;
    assert_eq!(
        fs::read_to_string(dir.path().join("journal/2026-04-01.md"))?,
        data.replace("[ ] Check costs", "[x] Check costs completed:: 2026-04-01")
    );
    Ok(())
}

#[test]
fn edits_preserve_neighbors_and_ignore_fenced_syntax() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let day = NaiveDate::from_ymd_opt(2026, 4, 1).unwrap();
    fs::create_dir(dir.path().join("journal"))?;
    let path = dir.path().join("journal/2026-04-01.md");
    let original = "- Old note\r\n\r\n## 09:15 — First\r\n\r\nParagraph\r\n\r\n## 09:15\r\n\r\n```md\r\n## sample\r\n- [ ] fake\r\n```\r\n- [ ] real\r\n";
    fs::write(&path, original)?;
    let mut book = Journal::open(dir.path())?;
    assert_eq!(book.rows(Filter::Open, "", day)?.len(), 1);
    let rows = book.rows(Filter::Journal, "", day)?;
    assert_eq!(rows.len(), 3);
    book.edit(&rows[1], "## Revised\n\nTwo\n\nParagraphs")?;
    assert_eq!(
        fs::read_to_string(path)?,
        original.replace(
            "First\r\n\r\nParagraph",
            "Revised\r\n\r\nTwo\r\n\r\nParagraphs"
        )
    );
    Ok(())
}

#[test]
fn an_unfinished_code_example_cannot_swallow_new_notes() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let day = NaiveDate::from_ymd_opt(2026, 4, 1).unwrap();
    let mut book = Journal::open(dir.path())?;
    let path = dir.path().join("journal/2026-04-01.md");
    let original = "## 10:00\n\n~~~md\n- [ ] Example\n";
    fs::write(&path, original)?;
    book.refresh()?;
    assert!(book.append(day, "New note").is_err());
    let section = &book.rows(Filter::Journal, "", day)?[0];
    assert!(book.add_child(section, "[ ] Work").is_err());
    assert_eq!(fs::read_to_string(&path)?, original);
    book.edit(section, "~~~md\n- [ ] Example\n~~~")?;
    book.append(day, "New note\n\n### Actions\n- [ ] Work")?;
    let tasks = book.rows(Filter::Open, "Work", day)?;
    assert_eq!(tasks[0].context, "New note › Actions");
    Ok(())
}

#[test]
fn retains_subsection_depth_for_the_feed() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let day = NaiveDate::from_ymd_opt(2026, 4, 1).unwrap();
    let mut book = Journal::open(dir.path())?;
    book.append(
        day,
        "## Review\n### Notes\n#### Details\n- [ ] Send **plan**",
    )?;
    let row = &book.rows(Filter::Journal, "", day)?[0];
    let parts = &row.section.as_ref().unwrap().parts;
    assert!(matches!(parts[0], axiolog::Part::Heading(3, _)));
    assert!(matches!(parts[1], axiolog::Part::Heading(4, _)));
    Ok(())
}

#[test]
fn diagrams_are_local_previews_and_fences_are_independent() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let day = NaiveDate::from_ymd_opt(2026, 4, 1).unwrap();
    let mut book = Journal::open(dir.path())?;
    let text = "```rust\nfn main() {}\n```\n```mermaid\nflowchart LR\n A[Write] --> B[Index]\n```\n~~~mermaid\nsequenceDiagram\n UI->>Store: Read\n~~~";
    book.append(day, text)?;
    let row = &book.rows(Filter::Journal, "", day)?[0];
    assert_eq!(row.text, text);
    let parts = &row.section.as_ref().unwrap().parts;
    assert_eq!(parts.len(), 3);
    for part in &parts[1..] {
        let axiolog::Part::Code(block) = part else {
            panic!()
        };
        assert!(block.diagram.as_ref().unwrap().contains("<svg"));
    }
    Ok(())
}
#[test]
fn knowledge_intersects_tags_and_separates_task_scope() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let day = NaiveDate::from_ymd_opt(2026, 4, 1).unwrap();
    let mut book = Journal::open(dir.path())?;
    book.append(day,"## Review\n#Client-A #project-b #project-b\n\n**Decision:** Adopt SQLite.\n### Facts\n- Schema version 3\n- [ ] Test #backend/db\n  - [ ] Benchmark\n- [ ] Publish\n\n```md\n#ignore\nFact: no\n```")?;
    book.append(day, "Other #client-a #project-b2")?;
    book.append(day, "Scratch `#ignored` https://example.org/#ignored")?;
    drop(book);
    let mut book = Journal::open(dir.path())?;
    let both = "#client-a tag:#PROJECT-B";
    let records = book.rows(Filter::Knowledge, both, day)?;
    assert_eq!(records.len(), 1);
    assert_eq!(
        records[0]
            .facts
            .iter()
            .map(|s| s.text.as_str())
            .collect::<Vec<_>>(),
        ["Adopt SQLite.", "Schema version 3"]
    );
    assert_eq!(book.rows(Filter::Facts, "#project-b sqlite", day)?.len(), 1);
    assert_eq!(book.rows(Filter::Knowledge, "tag:none", day)?.len(), 1);
    assert_eq!(book.rows(Filter::Open, both, day)?.len(), 3);
    assert_eq!(
        book.rows(Filter::Open, "#backend #project-b", day)?.len(),
        2
    );
    assert_eq!(book.rows(Filter::Open, "#backend publish", day)?.len(), 0);
    let tasks = book.rows(Filter::Open, "#backend/db benchmark", day)?;
    book.toggle(&tasks[0])?;
    assert_eq!(book.rows(Filter::Done, both, day)?.len(), 1);
    assert_eq!(book.topics()?.len(), 5);
    let current = book.rows(Filter::Knowledge, both, day)?;
    book.edit(&current[0], "## Review\n#client-a\n- [ ] Publish")?;
    assert_eq!(book.rows(Filter::Open, both, day)?.len(), 0);
    assert_eq!(book.rows(Filter::Facts, "", day)?, vec![]);
    assert_eq!(book.topics()?.len(), 2);
    Ok(())
}

#[test]
fn suggests_older_mentions_that_lack_selected_tags() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let day = NaiveDate::from_ymd_opt(2026, 4, 1).unwrap();
    let mut book = Journal::open(dir.path())?;
    book.append(day, "Project B approved by Client A")?;
    book.append(day, "Different project #client-a")?;
    book.append(day, "Review #project-b #client-a")?;
    let rows = book.rows(Filter::Mentions, "#client-a #project-b", day)?;
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].title(), "Project B approved by Client A");
    Ok(())
}

#[test]
fn statement_kinds_survive_nested_headings_and_explicit_overrides() -> anyhow::Result<()> {
    use axiolog::Kind::{Decision, Fact};
    let dir = tempfile::tempdir()?;
    let day = NaiveDate::from_ymd_opt(2026, 4, 1).unwrap();
    let mut book = Journal::open(dir.path())?;
    book.append(day,"## Review\n### Decisions\n- Choose a backup region\n#### Database\n**Fact:** Two replicas\n- Keep the primary\n- [ ] Recheck\n### Other\nNothing extracted\nFact: \n```\nFact: example\n```")?;
    let mixed = &book.rows(Filter::Facts, "", day)?[0];
    assert_eq!(
        mixed
            .facts
            .iter()
            .map(|s| (s.kind, s.text.as_str()))
            .collect::<Vec<_>>(),
        [
            (Decision, "Choose a backup region"),
            (Fact, "Two replicas"),
            (Decision, "Keep the primary")
        ]
    );
    assert_eq!(book.rows(Filter::FactsOnly, "", day)?[0].facts.len(), 1);
    assert_eq!(book.rows(Filter::Decisions, "", day)?[0].facts.len(), 2);
    Ok(())
}

#[test]
fn dimensions_intersect_and_parent_totals_count_each_row_once() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let day = NaiveDate::from_ymd_opt(2026, 4, 1).unwrap();
    let mut book = Journal::open(dir.path())?;
    book.append(day,"## Deploy\n#client=acme #cloud=AWS/ecs #cloud=aws/s3 #location=us\n- [ ] Back up #status=ready")?;
    book.append(day, "Other #client=acme2 #cloud=azure")?;
    book.append(day, "x=42 `#client=fake` #broken= #foo=a=b")?;
    assert_eq!(
        book.rows(Filter::Knowledge, "client=ACME #cloud=aws location=us", day)?
            .len(),
        1
    );
    assert_eq!(
        book.rows(Filter::Open, "client=acme cloud=aws/ecs #status=ready", day)?
            .len(),
        1
    );
    assert_eq!(
        book.rows(Filter::Knowledge, "#client #cloud", day)?.len(),
        2
    );
    assert_eq!(book.rows(Filter::Knowledge, "tag:none", day)?.len(), 1);
    let topics = book.topic_page("cloud", 0, 10)?;
    let aws = topics.iter().find(|t| t.name == "cloud=aws").unwrap();
    assert_eq!((aws.records, aws.tasks), (1, 1));
    let deploy = &book.rows(Filter::Knowledge, "client=acme", day)?[0];
    book.edit(deploy, "## Deploy\n#client=acme")?;
    assert_eq!(book.topic_page("aws", 0, 10)?, vec![]);
    Ok(())
}

#[test]
fn large_catalog_is_paged_and_profiles_survive_reopening() -> anyhow::Result<()> {
    use std::fmt::Write as _;
    let dir = tempfile::tempdir()?;
    let day = NaiveDate::from_ymd_opt(2026, 4, 1).unwrap();
    let mut data = String::new();
    for i in 0..10_000 {
        writeln!(data, "- Note #team=t{i:05}").unwrap();
    }
    std::fs::create_dir(dir.path().join("journal"))?;
    std::fs::write(dir.path().join("journal/2026-04-01.md"), data)?;
    let mut book = Journal::open(dir.path())?;
    book.append(
        day.succ_opt().unwrap(),
        "## Tag: #team=t09999\n\nDatabase maintainers.\n\n### Contacts\nOperations",
    )?;
    drop(book);
    let book = Journal::open(dir.path())?;
    assert_eq!(book.topic_page("", 9998, 8)?.len(), 3);
    assert_eq!(book.graph(None, "type:tag", 9998, 8)?.len(), 2);
    let tag = book.graph(None, "type:tag t09999", 0, 8)?;
    assert_eq!(tag.len(), 1);
    assert_eq!(
        book.graph(Some(tag[0].node.id), "type:record", 0, 8)?.len(),
        2
    );
    assert_eq!(book.topic_page("t09999", 0, 8)?[0].name, "team=t09999");
    assert_eq!(
        book.profile("team=t09999")?.unwrap().description,
        "Database maintainers."
    );
    Ok(())
}

#[test]
fn named_sections_can_define_statement_scope() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let day = NaiveDate::from_ymd_opt(2026, 4, 1).unwrap();
    let mut book = Journal::open(dir.path())?;
    book.append(day,"## Decisions\n#team=blue\n\nUse local storage.\n### Facts\n- Two nodes\n### Export\nWrite Markdown.\n- [ ] Implement")?;
    let decisions = book.rows(Filter::Decisions, "team=blue", day)?;
    assert_eq!(decisions.len(), 1);
    assert_eq!(decisions[0].facts.len(), 2);
    let facts = book.rows(Filter::FactsOnly, "team=blue", day)?;
    assert_eq!(facts[0].facts[0].text, "Two nodes");
    Ok(())
}

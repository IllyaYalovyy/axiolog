use axiolog::{Filter, Journal};
use std::fs;

#[test]
fn imported_list_is_one_searchable_record_and_reset_is_local() {
    let root = tempfile::tempdir().unwrap();
    let dir = root.path().join("journal");
    fs::create_dir(&dir).unwrap();
    let path = dir.join("2026-01-02.md");
    let source = [
        "## Trip",
        "#check-lists",
        "### Carry on",
        "- [ ] Passport #travel  ",
        "  - [X] Cable",
        "~~~",
        "- [x] Example",
        "~~~",
        "## Work",
        "See #checklist here",
        "- [x] Archive",
        "- [ ] Follow up #checklist",
        "## Home #checklist",
        "- [x] Cable",
    ]
    .join("\r\n");
    fs::write(&path, &source).unwrap();
    let day = "2026-01-02".parse().unwrap();
    let mut j = Journal::open(root.path()).unwrap();
    assert_eq!(j.rows(Filter::Checklists, "", day).unwrap().len(), 2);
    assert_eq!(j.rows(Filter::Open, "", day).unwrap().len(), 1);
    assert_eq!(j.rows(Filter::Done, "", day).unwrap().len(), 1);
    let trip = |j: &Journal| {
        j.rows(Filter::Checklists, "Passport #travel", day)
            .unwrap()
            .pop()
            .unwrap()
    };
    let row = trip(&j);
    assert_eq!(
        row.section.as_ref().unwrap().checklist_progress(),
        Some((1, 2))
    );
    assert!(j.update_checklist(&row, Some(6)).is_err());
    assert!(j.update_checklist(&row, Some(10)).is_err());
    j.update_checklist(&row, Some(3)).unwrap();
    assert!(j.update_checklist(&row, None).is_err());
    assert_eq!(
        fs::read_to_string(&path).unwrap(),
        source.replace("[ ] Passport", "[x] Passport")
    );
    drop(j);
    let mut j = Journal::open(root.path()).unwrap();
    assert_eq!(trip(&j).section.unwrap().checklist_progress(), Some((2, 2)));
    j.update_checklist(&trip(&j), None).unwrap();
    assert_eq!(
        fs::read_to_string(&path).unwrap(),
        source.replacen("[X] Cable", "[ ] Cable", 1)
    );
    fs::write(&path, "external edit").unwrap();
    assert!(j.update_checklist(&trip(&j), Some(3)).is_err());
    assert_eq!(fs::read_to_string(path).unwrap(), "external edit");
}

#[test]
fn classification_is_explicit_and_reversible() -> anyhow::Result<()> {
    use axiolog::{Period, Report};
    let root = tempfile::tempdir()?;
    let mut journal = Journal::open(root.path())?;
    let day = "2026-01-02".parse()?;
    let text = "## Review\n\n```md\n#checklist\n```\n- [ ] Draft #release scheduled:: 2026-01-03 started:: 2026-01-01\n- [x] Publish completed:: 2026-01-02";
    journal.append(day, text)?;
    let tasks = |j: &Journal| -> anyhow::Result<_> {
        let mut counts = vec![
            j.graph(None, "type:task", 0, 10)?.len(),
            j.topics()?
                .into_iter()
                .find(|t| t.name == "release")
                .unwrap()
                .tasks,
        ];
        for kind in [Report::Worked, Report::Completed, Report::Planned] {
            counts.push(
                j.rows(Filter::Report(kind, Period::Month(0)), "", day)?
                    .len(),
            );
        }
        Ok(counts)
    };
    assert_eq!(tasks(&journal)?, [2, 1, 1, 1, 1]);
    let section = |j: &Journal| j.rows(Filter::Journal, "", day).unwrap().pop().unwrap();
    let marked = format!("{text}\n\n#checklist #work");
    journal.edit(&section(&journal), &marked)?;
    assert_eq!(tasks(&journal)?, [0; 5]);
    let ticked = marked.replace("[ ] Draft", "[x] Draft");
    journal.edit(&section(&journal), &ticked)?;
    assert_eq!(section(&journal).text, ticked);
    journal.edit(&section(&journal), text)?;
    assert_eq!(tasks(&journal)?, [2, 1, 1, 1, 1]);
    Ok(())
}

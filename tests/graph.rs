use axiolog::{Filter, Journal};
use chrono::NaiveDate;
use std::fs;

fn day() -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 5, 1).unwrap()
}

#[test]
fn individual_statements_have_sources_and_directed_links() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let mut book = Journal::open(dir.path())?;
    book.append(day(),"## Constraints\n#project-b #cloud=aws\n\nFact: [[Client A]] requires offline use. ^offline\nFact: Export JSON.\n- [ ] Check [[Client A]]")?;
    book.append(
        day().succ_opt().unwrap(),
        "## Design\nDecision: Store locally [[based-on::^offline]] ^local\n- [ ] Test [[^local]]",
    )?;
    let find = |q: &str| book.graph(None, q, 0, 30);
    let items = find("type:fact #cloud #project-b offline")?;
    assert_eq!(items.len(), 1);
    let fact = &items[0].node;
    assert_eq!(fact.anchor.as_deref(), Some("offline"));
    assert_eq!(fact.day, Some(day()));
    assert_eq!(fact.line, Some(7));
    assert_eq!(find("type:fact offline json")?.len(), 0);
    let related = book.graph(Some(fact.id), "", 0, 30)?;
    assert!(
        related
            .iter()
            .any(|e| e.incoming && e.relation == "contains" && e.node.title == "Constraints")
    );
    assert!(
        related
            .iter()
            .any(|e| !e.incoming && e.relation == "tagged" && e.node.title == "#cloud=aws")
    );
    let choices = book.graph(Some(fact.id), "rel:based-on type:decision", 0, 30)?;
    assert_eq!(choices.len(), 1);
    assert!(choices[0].incoming);
    let reverse = book.graph(Some(choices[0].node.id), "rel:based-on", 0, 30)?;
    assert_eq!(reverse[0].node.id, fact.id);
    assert!(!reverse[0].incoming);
    let client = &find("type:concept client")?[0].node;
    assert_eq!(book.graph(Some(client.id), "rel:mentions", 0, 30)?.len(), 2);
    assert_eq!(
        book.graph(Some(choices[0].node.id), "type:task rel:references", 0, 30)?
            .len(),
        1
    );
    assert_eq!(book.graph_source(fact.id)?.unwrap().title(), "Constraints");
    Ok(())
}

#[test]
fn resolution_tracks_revisions_and_never_picks_a_duplicate() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let later = day().succ_opt().unwrap();
    let mut book = Journal::open(dir.path())?;
    book.append(day(), "Decision: Cache [[based-on::^limit]]")?;
    let targets = |book: &Journal| -> anyhow::Result<_> {
        let choice = book.graph(None, "type:decision", 0, 1)?[0].node.id;
        Ok(book.graph(Some(choice), "rel:based-on", 0, 10)?[0]
            .node
            .clone())
    };
    assert_eq!(targets(&book)?.kind, "Missing");
    book.append(later, "Fact: 10 requests ^limit")?;
    assert_eq!(targets(&book)?.kind, "Fact");
    let row = &book.rows(Filter::Day(later), "", later)?[0];
    book.edit(row, "## Capacity\n\nNew wording\nFact: 20 requests ^limit")?;
    assert_eq!(targets(&book)?.title, "20 requests");
    book.append(later, "Fact: 30 requests ^limit")?;
    let conflict = targets(&book)?;
    assert_eq!(conflict.kind, "Ambiguous");
    assert_eq!(book.graph(Some(conflict.id), "type:fact", 0, 10)?.len(), 2);
    drop(book);
    let mut book = Journal::open(dir.path())?;
    assert_eq!(targets(&book)?.kind, "Ambiguous");
    fs::remove_file(dir.path().join(format!("journal/{later}.md")))?;
    book.refresh()?;
    assert_eq!(targets(&book)?.kind, "Missing");
    fs::remove_file(dir.path().join(format!("journal/{}.md", day())))?;
    book.refresh()?;
    assert_eq!(book.graph(None, "", 0, 10)?, vec![]);
    Ok(())
}

#[test]
fn graph_ignores_examples_and_preserves_old_files() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let mut book = Journal::open(dir.path())?;
    let path = dir.path().join("journal/2026-05-01.md");
    let data = "- Fact: Older finding ^old\r\n## 09:00 — Log\r\n```md\r\nFact: [[fake]] ^old\r\n```\r\nText `[[ignored]]` and [[Topic]]\r\nDecision: See [[^old]]\r\n";
    fs::write(&path, data)?;
    book.refresh()?;
    assert_eq!(book.graph(None, "type:concept", 0, 20)?.len(), 1);
    assert_eq!(book.graph(None, "type:fact", 0, 20)?.len(), 1);
    assert_eq!(book.graph(None, "type:missing", 0, 20)?.len(), 0);
    assert_eq!(fs::read_to_string(path)?, data);
    Ok(())
}

#[test]
fn conflicting_names_are_visible_before_the_first_citation() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let mut book = Journal::open(dir.path())?;
    book.append(day(), "Fact: Verified ^rate\nDecision: Adopt it ^RATE")?;
    let duplicate = book.graph(None, "type:ambiguous", 0, 2)?;
    assert_eq!(duplicate.len(), 1);
    let candidates = book.graph(Some(duplicate[0].node.id), "rel:candidate", 0, 4)?;
    assert_eq!(candidates.len(), 2);
    assert!(candidates.iter().all(|hit| hit.node.conflicting));
    let row = book.graph_source(candidates[0].node.id)?.unwrap();
    book.edit(&row, "Fact: Verified ^rate\nDecision: Adopt it ^adopt")?;
    assert_eq!(book.graph(None, "type:ambiguous", 0, 2)?, vec![]);
    assert_eq!(book.graph(None, "type:missing", 0, 2)?, vec![]);
    assert!(book.statement_node(&row, row.facts[0].line).is_err());
    Ok(())
}

#[test]
fn search_and_page_fact_links_and_concept_backlinks() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let mut book = Journal::open(dir.path())?;
    book.append(day(), "## Evidence\nFact: First measurement [[Release train]] ^first\nFact: Repeated [[confirms::^FIRST]] [[Release  Train]]\nFact: Independent [[release train]]\n- [ ] Check [[^first]]")?;
    let topic = book.graph(None, "type:concept", 0, 3)?;
    assert_eq!(topic.len(), 1);
    let lookup = |offset| {
        book.graph(
            Some(topic[0].node.id),
            "type:fact rel:mentions release",
            offset,
            2,
        )
    };
    let first = lookup(0)?;
    let last = lookup(2)?;
    assert_eq!((first.len(), last.len()), (2, 1));
    assert!(!first.contains(&last[0]));
    let confirmed = book.graph(None, "type:fact rel:confirms", 0, 3)?;
    assert_eq!(confirmed.len(), 1);
    let source = book.graph(Some(confirmed[0].node.id), "rel:confirms measure", 0, 3)?;
    assert_eq!(source[0].node.anchor.as_deref(), Some("first"));
    let task = book.graph(None, "type:task", 0, 1)?;
    assert_eq!(
        book.graph_source(task[0].node.id)?.unwrap().title(),
        "Evidence"
    );
    Ok(())
}

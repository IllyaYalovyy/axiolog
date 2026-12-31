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
    journal.toggle(&tasks[0])?;
    drop(journal);
    let journal = Journal::open(root.path())?;
    assert_eq!(journal.rows(Filter::Today, "", today)?, vec![]);
    assert_eq!(journal.rows(Filter::Done, "juniper costs", today)?.len(), 1);
    assert_eq!(
        fs::read_to_string(root.path().join("journal/2026-12-30.md"))?,
        "- Juniper meeting\n  - [x] Review costs scheduled:: 2026-12-31\n"
    );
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
    journal.toggle(&tasks[0])?;
    assert_eq!(
        fs::read_to_string(&path)?,
        original.replacen("[ ]", "[x]", 1)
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

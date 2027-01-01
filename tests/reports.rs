use axiolog::{Filter, Journal, Period, Report};
use chrono::NaiveDate;

fn date(s: &str) -> NaiveDate {
    s.parse().unwrap()
}

#[test]
fn calendar_reports_include_overlap_and_keep_history_after_reopening() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let today = date("2027-01-09");
    let mut book = Journal::open(dir.path())?;
    book.append(
        date("2026-01-01"),
        "## Migration\n#project=a\n- [ ] Move data",
    )?;
    let task = |book: &Journal| -> anyhow::Result<_> {
        Ok(book.rows(Filter::RelatedTasks, "", today)?.remove(0))
    };
    book.progress(&task(&book)?, date("2026-11-29"))?;
    assert_eq!(book.rows(Filter::Active, "", today)?.len(), 1);
    book.progress(&task(&book)?, date("2026-12-03"))?;
    assert_eq!(book.rows(Filter::Active, "", today)?, vec![]);
    book.progress(&task(&book)?, date("2026-12-27"))?;
    book.toggle_on(&task(&book)?, date("2026-12-31"))?;
    book.toggle_on(&task(&book)?, date("2027-01-01"))?;
    drop(book);
    let book = Journal::open(dir.path())?;
    let count = |kind, q| {
        book.rows(Filter::Report(kind, Period::Month(-1)), q, today)
            .map(|r| r.len())
    };
    assert_eq!(count(Report::Worked, "#project=a data")?, 1);
    assert_eq!(count(Report::Completed, "#project=b")?, 0);
    assert_eq!(count(Report::Completed, "")?, 1);
    assert_eq!(
        book.rows(Filter::Report(Report::Worked, Period::Month(0)), "", today)?,
        vec![]
    );
    assert_eq!(book.rows(Filter::Active, "", today)?, vec![]);
    assert_eq!(book.rows(Filter::Open, "", today)?.len(), 1);
    Ok(())
}

#[test]
fn plans_exclude_due_only_and_done_and_unknown_dates_are_not_invented() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let today = date("2026-12-31");
    let mut book = Journal::open(dir.path())?;
    book.append(date("2026-11-01"),"## Release\n- [ ] Old started:: 2026-10-20\n- [ ] Closed started:: 2026-10-01 paused:: 2026-10-31\n- [x] Unknown\n- [x] Done scheduled:: 2027-01-01 completed:: 2026-11-01\n- [ ] First scheduled:: 2027-01-01\n- [ ] Last scheduled:: 2027-03-31\n- [ ] Next scheduled:: 2027-04-01\n- [ ] Due due:: 2027-02-13")?;
    let last = Period::Month(-1);
    let quarter = Period::Quarter(1);
    assert_eq!(
        quarter.bounds(today),
        (date("2027-01-01"), date("2027-03-31"))
    );
    assert_eq!(
        Period::Month(-1).bounds(date("2024-03-31")).1,
        date("2024-02-29")
    );
    assert_eq!(
        book.rows(Filter::Report(Report::Worked, last), "", today)?
            .len(),
        1
    );
    assert_eq!(
        book.rows(Filter::Report(Report::Worked, quarter), "", today)?,
        vec![]
    );
    assert_eq!(
        book.rows(Filter::Report(Report::Completed, last), "", today)?
            .len(),
        1
    );
    let (rows, total) = book.page_with_total(
        Filter::Report(Report::Planned, quarter),
        "release",
        today,
        1,
        1,
    )?;
    assert_eq!(total, 2);
    assert!(rows[0].title().starts_with("Last"));
    Ok(())
}

#[test]
fn editing_an_existing_checkbox_preserves_dated_history_and_code_examples() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let now = chrono::Local::now().date_naive();
    let mut book = Journal::open(dir.path())?;
    book.append(now, "## Agenda\n- [ ] First\n```md\n- [ ] Example\n```")?;
    let row = book.rows(Filter::Journal, "", now)?.remove(0);
    book.edit(&row, &row.text.replace("[ ]", "[x]"))?;
    let filter = Filter::Report(Report::Completed, Period::Month(0));
    let done = book.rows(filter, "", now)?;
    assert_eq!(done.len(), 1);
    assert_eq!(done[0].task_title(), "First");
    assert!(
        book.rows(Filter::Journal, "", now)?[0]
            .text
            .contains("- [x] Example\n```")
    );
    book.edit(&done[0], &done[0].text.replace("[x]", "[ ]"))?;
    assert!(
        book.rows(Filter::Open, "", now)?[0]
            .text
            .contains("reopened::")
    );
    assert_eq!(book.rows(filter, "", now)?.len(), 1);
    assert_eq!(book.graph(None, "type:task", 0, 1)?[0].node.title, "First");
    Ok(())
}

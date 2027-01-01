use axiolog::Journal;
use std::fs;

#[test]
fn attachments_preserve_files_and_create_portable_links() {
    let dir = tempfile::tempdir().unwrap();
    let vault = dir.path().join("vault");
    let journal = Journal::open(&vault).unwrap();
    let picture = dir.path().join("Plan (1) #2.PNG");
    let doc = dir.path().join("résumé.pdf");
    fs::write(&picture, "original").unwrap();
    fs::write(&doc, "document").unwrap();
    let links = journal.attach(&[picture.clone(), doc]).unwrap();
    assert_eq!(
        links[0],
        r"![Plan (1) \#2.PNG](../assets/Plan%20%281%29%20%232.PNG)"
    );
    assert_eq!(links[1], "[résumé.pdf](../assets/r%C3%A9sum%C3%A9.pdf)");
    fs::write(&picture, "new").unwrap();
    let second = journal.attach(&[picture]).unwrap();
    assert!(second[0].ends_with("%232-2.PNG)"));
    assert_eq!(
        fs::read_to_string(vault.join("assets/Plan (1) #2.PNG")).unwrap(),
        "original"
    );
    assert_eq!(
        fs::read_to_string(vault.join("assets/Plan (1) #2-2.PNG")).unwrap(),
        "new"
    );
}

#[cfg(unix)]
#[test]
fn attachments_never_write_through_a_linked_assets_directory() {
    let dir = tempfile::tempdir().unwrap();
    let vault = dir.path().join("vault");
    let journal = Journal::open(&vault).unwrap();
    std::os::unix::fs::symlink(dir.path(), vault.join("assets")).unwrap();
    let source = dir.path().join("manual.pdf");
    fs::write(&source, "manual").unwrap();
    assert!(journal.attach(&[source]).is_err());
    assert!(!dir.path().join("manual-2.pdf").exists());
}

#[test]
fn failed_selection_keeps_the_vault_free_of_partial_copies() {
    let dir = tempfile::tempdir().unwrap();
    let journal = Journal::open(dir.path()).unwrap();
    let doc = dir.path().join("guide.txt");
    fs::write(&doc, "guide").unwrap();
    assert!(journal.attach(&[doc, dir.path().to_owned()]).is_err());
    assert_eq!(fs::read_dir(dir.path().join("assets")).unwrap().count(), 0);
}

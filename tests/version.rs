#[test]
fn version_works_without_opening_a_vault() {
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_axiolog"))
        .arg("--version")
        .output()
        .unwrap();
    assert!(output.status.success());
    assert_eq!(
        output.stdout,
        concat!("Axiolog ", env!("CARGO_PKG_VERSION"), "\n").as_bytes()
    );
}

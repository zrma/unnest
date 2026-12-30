#[test]
fn cli_fixtures() {
    assert!(
        std::process::Command::new("python3")
            .arg("tests/smoke.py")
            .arg(env!("CARGO_BIN_EXE_unnest"))
            .status()
            .unwrap()
            .success()
    );
}

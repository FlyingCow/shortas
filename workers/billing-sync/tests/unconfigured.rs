//! Without `billing.polar` the worker has nothing to do: it says so and exits
//! successfully, without touching the database.

use std::process::Command;

#[test]
fn exits_cleanly_when_billing_is_not_configured() {
    let dir = std::env::temp_dir().join(format!("billing-sync-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    // A database that does not exist: reaching for it would fail the run.
    std::fs::write(dir.join("default.toml"), "[database]\nhost = \"127.0.0.1\"\nport = 1\nusername = \"x\"\npassword = \"x\"\ndatabase = \"x\"\nmax_connections = 1\n").unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_billing-sync"))
        .env("APP_CONFIG_PATH", &dir)
        .env("APP_RUN_MODE", "test")
        .env_remove("LOKI_URL")
        .env("RUST_LOG", "info")
        .output()
        .unwrap();
    std::fs::remove_dir_all(&dir).ok();

    let logs = String::from_utf8_lossy(&output.stdout).to_string() + &String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{logs}");
    assert!(logs.contains("Billing is not configured"), "{logs}");
}

// tests/end_to_end.rs
//
// Story 1: Full TDD workflow enforced by the ratchet binary.

mod common;

use common::TestDir;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const EXPECTED_HELP: &str = "tdd-ratchet enforces strict TDD for Rust projects. New tests must fail in one committed run before they are allowed to pass in a later committed run, using the trusted `.test-status.json` ledger plus git history as the record.\n\nUsage: cargo ratchet [--init] [--help] [--version [--json]]\n\nPrerequisite:\n  cargo-nextest must be installed and available as `cargo nextest`.\n\nWithout flags, cargo ratchet runs `cargo nextest`, compares the results with the committed ledger, enforces the pending→passing workflow, and writes a preview to `.test-status.json`. On pull requests, the trusted ledger workflow validates and commits that output; developers do not hand-edit it.\n\nTo rename or remove a tracked test, put this in `.tdd-ratchet.json`, with names as the ledger spells them, and delete it once the workflow has recorded the change:\n  {\"renames\": {\"<new name>\": \"<old name>\"}, \"removals\": [\"<name>\"]}\n\nOptions:\n  --init          Create the one-time adoption snapshot before enabling the trusted workflow\n  --help, -h      Print help\n  --version, -V   Print version; combine with --json for machine-readable metadata\n  --json          Format --version output as JSON\n\nExamples:\n  $ cargo ratchet --init            # Bootstrap the adoption snapshot once\n  $ cargo ratchet                   # Run tests with ratchet enforcement\n  $ cargo ratchet --version --json  # Print machine-readable version metadata\n";

fn cargo_bin() -> PathBuf {
    if let Some(path) = std::env::var_os("CARGO_BIN_EXE_cargo-ratchet") {
        return PathBuf::from(path);
    }

    let exe = std::env::current_exe().expect("test binary path should be available");
    exe.parent()
        .and_then(|deps_dir| deps_dir.parent())
        .map(|target_debug_dir| target_debug_dir.join("cargo-ratchet"))
        .filter(|path| path.is_file())
        .expect("cargo-ratchet binary should exist next to integration test binaries")
}

/// Resolve RUSTUP_HOME for subprocess isolation. When HOME is overridden
/// for git config isolation, Rustup can't find the toolchain unless we
/// explicitly pass through the real RUSTUP_HOME / CARGO_HOME.
fn rustup_home() -> PathBuf {
    if let Ok(val) = std::env::var("RUSTUP_HOME") {
        PathBuf::from(val)
    } else {
        // Default: $HOME/.rustup
        let real_home = std::env::var("HOME").unwrap_or_else(|_| "/root".into());
        PathBuf::from(real_home).join(".rustup")
    }
}

fn cargo_home() -> PathBuf {
    if let Ok(val) = std::env::var("CARGO_HOME") {
        PathBuf::from(val)
    } else {
        let real_home = std::env::var("HOME").unwrap_or_else(|_| "/root".into());
        PathBuf::from(real_home).join(".cargo")
    }
}

fn set_test_file(dir: &Path, file_name: &str, body: &str) {
    fs::write(dir.join("tests").join(file_name), body).unwrap();
}

/// Create a minimal Rust project with git repo in the given dir.
fn create_test_project(dir: &Path) {
    // Init git repo
    Command::new("git")
        .args(["init"])
        .current_dir(dir)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("HOME", dir)
        .output()
        .unwrap();
    Command::new("git")
        .args(["config", "user.email", "test@test.com"])
        .current_dir(dir)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("HOME", dir)
        .output()
        .unwrap();
    Command::new("git")
        .args(["config", "user.name", "Test"])
        .current_dir(dir)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("HOME", dir)
        .output()
        .unwrap();

    // Cargo.toml
    fs::write(
        dir.join("Cargo.toml"),
        r#"[package]
name = "test-project"
version = "0.1.0"
edition = "2024"
"#,
    )
    .unwrap();

    fs::create_dir_all(dir.join("src")).unwrap();
    fs::write(dir.join("src/lib.rs"), "").unwrap();
    fs::create_dir_all(dir.join("tests")).unwrap();

    // Initial commit
    git_add_commit(dir, "Initial project");
}

fn git_add_commit(dir: &Path, msg: &str) {
    Command::new("git")
        .args(["add", "-A"])
        .current_dir(dir)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("HOME", dir)
        .output()
        .unwrap();
    Command::new("git")
        .args(["commit", "-m", msg, "--allow-empty"])
        .current_dir(dir)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("HOME", dir)
        .output()
        .unwrap();
}

fn run_ratchet(dir: &Path) -> (bool, String) {
    let output = Command::new(cargo_bin())
        .current_dir(dir)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("HOME", dir)
        .env("RUSTUP_HOME", rustup_home())
        .env("CARGO_HOME", cargo_home())
        .output()
        .unwrap();
    let out = String::from_utf8_lossy(&output.stdout).to_string()
        + &String::from_utf8_lossy(&output.stderr);
    (output.status.success(), out)
}

fn run_ratchet_init(dir: &Path) -> (bool, String) {
    let output = Command::new(cargo_bin())
        .arg("--init")
        .current_dir(dir)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("HOME", dir)
        .env("RUSTUP_HOME", rustup_home())
        .env("CARGO_HOME", cargo_home())
        .output()
        .unwrap();
    let out = String::from_utf8_lossy(&output.stdout).to_string()
        + &String::from_utf8_lossy(&output.stderr);
    (output.status.success(), out)
}

fn run_ratchet_args(dir: &Path, args: &[&str]) -> (bool, String) {
    let output = run_ratchet_output(dir, args);
    let out = String::from_utf8_lossy(&output.stdout).to_string()
        + &String::from_utf8_lossy(&output.stderr);
    (output.status.success(), out)
}

fn run_ratchet_output(dir: &Path, args: &[&str]) -> Output {
    Command::new(cargo_bin())
        .args(args)
        .current_dir(dir)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("HOME", dir)
        .env("RUSTUP_HOME", rustup_home())
        .env("CARGO_HOME", cargo_home())
        .output()
        .unwrap()
}

/// Add the gatekeeper test to a test project.
/// Fresh-start runs still require the gatekeeper before they can succeed.
fn add_gatekeeper(dir: &Path) {
    fs::write(
        dir.join("tests/gatekeeper.rs"),
        r#"
#[test]
fn tdd_ratchet_gatekeeper() {
    if std::env::var("TDD_RATCHET").is_err() {
        panic!("Run tdd-ratchet instead of cargo test.");
    }
}
"#,
    )
    .unwrap();
}

fn set_status_renames(dir: &Path, renames: &[(&str, &str)]) {
    let instructions_path = dir.join(".tdd-ratchet.json");
    let mut instructions: serde_json::Value = if instructions_path.exists() {
        serde_json::from_str(&fs::read_to_string(&instructions_path).unwrap()).unwrap()
    } else {
        serde_json::json!({})
    };

    let renames_object = renames
        .iter()
        .map(|(new_name, old_name)| {
            (
                (*new_name).to_string(),
                serde_json::Value::String((*old_name).to_string()),
            )
        })
        .collect();

    instructions["renames"] = serde_json::Value::Object(renames_object);

    fs::write(
        &instructions_path,
        serde_json::to_string_pretty(&instructions).unwrap() + "\n",
    )
    .unwrap();
}

fn set_status_removals(dir: &Path, removals: &[&str]) {
    let instructions_path = dir.join(".tdd-ratchet.json");
    let mut instructions: serde_json::Value = if instructions_path.exists() {
        serde_json::from_str(&fs::read_to_string(&instructions_path).unwrap()).unwrap()
    } else {
        serde_json::json!({})
    };

    instructions["removals"] = serde_json::Value::Array(
        removals
            .iter()
            .map(|name| serde_json::Value::String((*name).to_string()))
            .collect(),
    );

    fs::write(
        &instructions_path,
        serde_json::to_string_pretty(&instructions).unwrap() + "\n",
    )
    .unwrap();
}

#[test]
fn init_creates_empty_status_file() {
    let dir = TestDir::new();
    create_test_project(dir.path());

    let (ok, out) = run_ratchet_init(dir.path());
    assert!(ok, "init should succeed: {out}");
    assert!(
        dir.path().join(".test-status.json").exists(),
        "Status file should be created"
    );
    dir.pass();
}

#[test]
fn init_after_committed_ledger_deletion_is_rejected() {
    let dir = TestDir::new();
    create_test_project(dir.path());
    add_gatekeeper(dir.path());

    let (ok, out) = run_ratchet_init(dir.path());
    assert!(ok, "initial adoption should succeed: {out}");
    git_add_commit(dir.path(), "Adopt tdd-ratchet");

    fs::remove_file(dir.path().join(".test-status.json")).unwrap();
    git_add_commit(dir.path(), "Delete the ledger");

    let (ok, out) = run_ratchet_init(dir.path());
    assert!(!ok, "reinitialization after deletion must fail: {out}");
    assert!(
        out.contains("already adopted") && out.contains("restore"),
        "failure should explain that history, not a new adoption, is authoritative: {out}"
    );
    dir.pass();
}

#[test]
fn removal_requests_are_read_from_the_separate_instruction_file() {
    let dir = TestDir::new();
    create_test_project(dir.path());
    add_gatekeeper(dir.path());

    let (ok, out) = run_ratchet_init(dir.path());
    assert!(ok, "initial adoption should succeed: {out}");
    git_add_commit(dir.path(), "Adopt tdd-ratchet");

    set_test_file(
        dir.path(),
        "retire_via_instruction.rs",
        r#"
#[test]
fn retire_via_instruction() {
    panic!("expected red test");
}
"#,
    );
    let (ok, out) = run_ratchet(dir.path());
    assert!(ok, "the failing test should become pending: {out}");
    git_add_commit(dir.path(), "Record the pending test");

    fs::remove_file(dir.path().join("tests/retire_via_instruction.rs")).unwrap();
    fs::write(
        dir.path().join(".tdd-ratchet.json"),
        r#"{"removals":["test-project::retire_via_instruction$retire_via_instruction"]}"#,
    )
    .unwrap();

    let (ok, out) = run_ratchet(dir.path());
    assert!(
        ok,
        "the separate instruction file should authorize retirement: {out}"
    );
    let status = fs::read_to_string(dir.path().join(".test-status.json")).unwrap();
    assert!(
        !status.contains("retire_via_instruction$retire_via_instruction"),
        "retired test should be absent from the generated ledger: {status}"
    );
    dir.pass();
}

#[test]
fn version_flag_prints_version_without_running_ratchet() {
    let dir = TestDir::new();
    create_test_project(dir.path());

    let (ok, out) = run_ratchet_args(dir.path(), &["--version"]);
    assert!(ok, "--version should succeed: {out}");
    assert_eq!(
        out.trim(),
        format!("cargo-ratchet {}", env!("CARGO_PKG_VERSION"))
    );
    assert!(
        !dir.path().join(".test-status.json").exists(),
        "--version should not run the ratchet"
    );
    dir.pass();
}

#[test]
fn help_flag_prints_usage_without_running_ratchet() {
    let dir = TestDir::new();
    create_test_project(dir.path());

    let (ok, out) = run_ratchet_args(dir.path(), &["--help"]);
    assert!(ok, "--help should succeed: {out}");
    assert!(out.contains("Usage: cargo ratchet [--init] [--help] [--version [--json]]"));
    assert!(
        out.contains("New tests must fail in one committed run before they are allowed to pass")
    );
    assert!(out.contains("Without flags, cargo ratchet runs `cargo nextest`"));
    assert!(out.contains("Examples:"));
    assert!(out.contains("$ cargo ratchet --init"));
    assert!(out.contains("$ cargo ratchet"));
    assert!(
        !dir.path().join(".test-status.json").exists(),
        "--help should not run the ratchet"
    );
    dir.pass();
}

#[test]
fn help_output_is_complete_and_stable() {
    let dir = TestDir::new();

    for args in [&["--help"][..], &["ratchet", "--help"][..]] {
        let output = run_ratchet_output(dir.path(), args);
        assert!(output.status.success());
        assert_eq!(String::from_utf8_lossy(&output.stdout), EXPECTED_HELP);
        assert!(output.stderr.is_empty());
    }
    assert!(!dir.path().join(".test-status.json").exists());
    dir.pass();
}

#[test]
fn unknown_option_is_rejected_before_project_inspection() {
    let dir = TestDir::new();

    let output = run_ratchet_output(dir.path(), &["--not-a-real-option"]);

    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    assert_eq!(
        String::from_utf8_lossy(&output.stderr),
        "tdd-ratchet: unrecognized option `--not-a-real-option`\nRun `cargo ratchet --help` for usage.\n"
    );
    assert!(!dir.path().join(".test-status.json").exists());
    dir.pass();
}

#[test]
fn result_preservation_exceptions_are_rejected_before_project_inspection() {
    let dir = TestDir::new();

    let output = run_ratchet_output(
        dir.path(),
        &["--preserve-passing", "test-project::policy$external_policy"],
    );

    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    assert_eq!(
        String::from_utf8_lossy(&output.stderr),
        "tdd-ratchet: unrecognized option `--preserve-passing`\nRun `cargo ratchet --help` for usage.\n"
    );
    assert!(!dir.path().join(".test-status.json").exists());
    dir.pass();
}

#[test]
fn init_preserves_nextest_failure_and_does_not_write_ledger() {
    let dir = TestDir::new();
    create_test_project(dir.path());
    fs::remove_file(dir.path().join("Cargo.toml")).unwrap();
    git_add_commit(dir.path(), "Remove the manifest");

    let output = run_ratchet_output(dir.path(), &["--init"]);
    let stderr = String::from_utf8_lossy(&output.stderr);

    assert!(!output.status.success());
    assert!(
        output.stdout.is_empty(),
        "stdout: {}",
        String::from_utf8_lossy(&output.stdout)
    );
    assert!(
        stderr.contains("tdd-ratchet: `cargo nextest` failed (exit status:")
            && stderr.contains("could not find `Cargo.toml`")
            && stderr.contains(
                "Fix the Cargo or Nextest error above, then rerun `cargo ratchet --init`."
            ),
        "stderr should preserve the cause and relevant recovery: {stderr}"
    );
    assert!(
        !dir.path().join(".test-status.json").exists(),
        "a failed test run must not create the trusted ledger"
    );

    let ordinary_output = run_ratchet_output(dir.path(), &[]);
    let ordinary_stderr = String::from_utf8_lossy(&ordinary_output.stderr);
    assert!(!ordinary_output.status.success());
    assert!(ordinary_stderr.contains("could not find `Cargo.toml`"));
    assert!(
        !ordinary_stderr.contains("gatekeeper"),
        "a runner failure must not be misreported as a derived ratchet violation: {ordinary_stderr}"
    );
    assert!(!dir.path().join(".test-status.json").exists());
    dir.pass();
}

#[test]
fn running_outside_git_repo_shows_actionable_error() {
    let dir = TestDir::new();

    let (ok, out) = run_ratchet(dir.path());
    assert!(!ok, "run outside git repo should fail: {out}");
    assert!(
        out.contains(
            "tdd-ratchet: not a git repository. tdd-ratchet must be run inside a git repository."
        ),
        "primary error should explain how to run the tool: {out}"
    );
    assert!(
        out.contains("Caused by:"),
        "error should retain lower-level cause: {out}"
    );
    dir.pass();
}

#[test]
fn running_in_repo_without_commits_shows_init_guidance() {
    let dir = TestDir::new();
    Command::new("git")
        .args(["init"])
        .current_dir(dir.path())
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("HOME", dir.path())
        .output()
        .unwrap();

    let (ok, out) = run_ratchet(dir.path());
    assert!(!ok, "run without commits should fail: {out}");
    assert!(
        out.contains("Commit the project first")
            && out.contains("run `cargo ratchet --init` once")
            && out.contains("trusted ledger workflow"),
        "primary error should explain the unborn-branch workflow: {out}"
    );
    assert!(
        out.contains("Caused by:"),
        "error should retain lower-level cause: {out}"
    );
    dir.pass();
}

#[test]
fn happy_path_tdd_workflow() {
    let dir = TestDir::new();
    create_test_project(dir.path());

    // Step 1: Init ratchet
    let (ok, out) = run_ratchet_init(dir.path());
    assert!(ok, "init should succeed: {out}");
    add_gatekeeper(dir.path());
    git_add_commit(dir.path(), "Add ratchet status file");

    // Step 2: Add a FAILING test
    fs::write(
        dir.path().join("tests/my_feature.rs"),
        r#"
#[test]
fn my_feature_test() {
    panic!("Not yet implemented");
}
"#,
    )
    .unwrap();

    // Step 3: Run ratchet — should succeed, test tracked as pending
    let (ok, out) = run_ratchet(dir.path());
    assert!(ok, "Ratchet should accept failing new test: {out}");
    git_add_commit(dir.path(), "Add failing test");

    // Step 4: Make the test pass
    fs::write(
        dir.path().join("tests/my_feature.rs"),
        r#"
#[test]
fn my_feature_test() {
    assert_eq!(2 + 2, 4);
}
"#,
    )
    .unwrap();

    // Step 5: Run ratchet — should succeed, test promoted to passing
    let (ok, out) = run_ratchet(dir.path());
    assert!(ok, "Ratchet should accept now-passing test: {out}");
    git_add_commit(dir.path(), "Implement feature");
    dir.pass();
}

#[test]
fn rename_commit_transfers_test_identity() {
    let dir = TestDir::new();
    create_test_project(dir.path());

    let (ok, out) = run_ratchet_init(dir.path());
    assert!(ok, "init should succeed: {out}");
    add_gatekeeper(dir.path());
    git_add_commit(dir.path(), "Init ratchet");

    set_test_file(
        dir.path(),
        "rename_me.rs",
        r#"
#[test]
fn old_name() {
    panic!("not implemented yet");
}
"#,
    );
    let (ok, out) = run_ratchet(dir.path());
    assert!(ok, "Old failing test should be accepted: {out}");
    git_add_commit(dir.path(), "Add failing test");

    set_test_file(
        dir.path(),
        "rename_me.rs",
        r#"
#[test]
fn old_name() {
    assert!(true);
}
"#,
    );
    let (ok, out) = run_ratchet(dir.path());
    assert!(ok, "Old test should promote to passing: {out}");
    git_add_commit(dir.path(), "Make test pass");

    set_test_file(
        dir.path(),
        "rename_me.rs",
        r#"
#[test]
fn new_name() {
    assert!(true);
}
"#,
    );
    set_status_renames(
        dir.path(),
        &[(
            "test-project::rename_me$new_name",
            "test-project::rename_me$old_name",
        )],
    );

    let (ok, out) = run_ratchet(dir.path());
    assert!(ok, "Rename commit should succeed: {out}");

    let status = fs::read_to_string(dir.path().join(".test-status.json")).unwrap();
    let status_json: serde_json::Value = serde_json::from_str(&status).unwrap();
    assert!(
        status.contains("test-project::rename_me$new_name"),
        "Renamed test should be tracked under the new name: {status}"
    );
    assert!(
        status_json["tests"]
            .as_object()
            .is_some_and(|tests| !tests.contains_key("test-project::rename_me$old_name")),
        "Old test name should be removed from tracked tests after rename: {status}"
    );
    assert!(
        status.contains("\"renames\""),
        "Rename commit should preserve renames for history: {status}"
    );
    assert!(
        out.contains("remove") && out.contains("renames"),
        "Rename commit should warn that renames can be removed: {out}"
    );

    git_add_commit(dir.path(), "Rename tracked test");
    dir.pass();
}

#[test]
fn uncommitted_status_file_edits_do_not_change_ratchet_input() {
    let dir = TestDir::new();
    create_test_project(dir.path());

    let (ok, out) = run_ratchet_init(dir.path());
    assert!(ok, "init should succeed: {out}");
    add_gatekeeper(dir.path());
    git_add_commit(dir.path(), "Init ratchet");

    fs::write(
        dir.path().join("tests/bypass.rs"),
        r#"
#[test]
fn looks_pending_but_never_committed() {
    assert!(true);
}
"#,
    )
    .unwrap();

    let status_path = dir.path().join(".test-status.json");
    let mut edited_status: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&status_path).unwrap()).unwrap();
    edited_status["tests"]["test-project::bypass$looks_pending_but_never_committed"] =
        serde_json::Value::String("pending".to_string());
    fs::write(
        &status_path,
        serde_json::to_string_pretty(&edited_status).unwrap() + "\n",
    )
    .unwrap();

    let (ok, out) = run_ratchet(dir.path());
    assert!(!ok, "Ratchet should ignore uncommitted status edit: {out}");
    assert!(
        out.contains("looks_pending_but_never_committed"),
        "Should reject the passing test based on committed input: {out}"
    );
    dir.pass();
}

#[test]
fn first_run_without_committed_status_accepts_failing_test() {
    let dir = TestDir::new();
    create_test_project(dir.path());

    add_gatekeeper(dir.path());
    set_test_file(
        dir.path(),
        "new_feature.rs",
        r#"
#[test]
fn starts_failing() {
    panic!("not implemented yet");
}
"#,
    );
    git_add_commit(dir.path(), "Add gatekeeper and failing test");

    let (ok, out) = run_ratchet(dir.path());
    assert!(ok, "Fresh start should accept a new failing test: {out}");
    let status = fs::read_to_string(dir.path().join(".test-status.json")).unwrap();
    assert!(
        status.contains("starts_failing") && status.contains("pending"),
        "Fresh start should write pending status: {status}"
    );
    dir.pass();
}

#[test]
fn first_run_without_committed_status_rejects_passing_test() {
    let dir = TestDir::new();
    create_test_project(dir.path());

    add_gatekeeper(dir.path());
    set_test_file(
        dir.path(),
        "cheater.rs",
        r#"
#[test]
fn passes_on_first_run() {
    assert!(true);
}
"#,
    );
    git_add_commit(dir.path(), "Add gatekeeper and passing test");

    let (ok, out) = run_ratchet(dir.path());
    assert!(!ok, "Fresh start should reject a new passing test: {out}");
    assert!(
        out.contains("passes_on_first_run"),
        "Should name the passing test from the fresh start run: {out}"
    );
    dir.pass();
}

#[test]
fn rejects_test_that_passes_immediately() {
    let dir = TestDir::new();
    create_test_project(dir.path());

    let (ok, _) = run_ratchet_init(dir.path());
    assert!(ok);
    add_gatekeeper(dir.path());
    git_add_commit(dir.path(), "Init ratchet");

    // Add a test that passes immediately
    fs::write(
        dir.path().join("tests/cheater.rs"),
        r#"
#[test]
fn cheater_test() {
    assert!(true);
}
"#,
    )
    .unwrap();

    let (ok, out) = run_ratchet(dir.path());
    assert!(
        !ok,
        "Ratchet should reject test that passes immediately: {out}"
    );
    assert!(
        out.contains("cheater_test"),
        "Should name the offending test: {out}"
    );
    dir.pass();
}

/// The demo that opens the site is a real run. The whole output has timings, a
/// temporary path and paragraph-long lines, so it is cut at each `[...]` and
/// before the closing rule.
#[test]
fn site_opens_with_a_refused_test() {
    let shown = "\
[...]
tdd-ratchet: strict TDD violation
[...]
    ✗ New test passed without failing first: test-project::cheater$cheater_test";

    let dir = TestDir::new();
    create_test_project(dir.path());
    let (ok, out) = run_ratchet_init(dir.path());
    assert!(ok, "init should succeed: {out}");
    add_gatekeeper(dir.path());
    git_add_commit(dir.path(), "Init ratchet");
    set_test_file(
        dir.path(),
        "cheater.rs",
        "#[test]\nfn cheater_test() {\n    assert!(true);\n}\n",
    );

    let (ok, out) = run_ratchet(dir.path());
    assert!(!ok, "the ratchet should refuse the new test: {out}");
    let mut printed = out.lines();
    for line in shown.lines().filter(|line| *line != "[...]") {
        assert!(
            printed.any(|real| real == line),
            "the run must print this line, below the ones shown before it:\n{line}\n\nIt printed:\n{out}"
        );
    }

    let demo = format!("<pre><span class=\"cmd\">$ cargo ratchet</span>\n{shown}</pre>");
    let site = include_str!("../docs/index.html");
    let first_block = site.find("<pre").map_or("", |start| &site[start..]);
    assert!(
        first_block.starts_with(&demo),
        "the first code block in docs/index.html must be this real run:\n{demo}"
    );
    dir.pass();
}

#[test]
fn rename_is_rejected_when_old_name_still_appears_in_results() {
    let dir = TestDir::new();
    create_test_project(dir.path());

    let (ok, out) = run_ratchet_init(dir.path());
    assert!(ok, "init should succeed: {out}");
    add_gatekeeper(dir.path());
    git_add_commit(dir.path(), "Init ratchet");

    set_test_file(
        dir.path(),
        "rename_conflict.rs",
        r#"
#[test]
fn old_name() {
    panic!("not implemented yet");
}
"#,
    );
    let (ok, out) = run_ratchet(dir.path());
    assert!(ok, "Old failing test should be accepted: {out}");
    git_add_commit(dir.path(), "Add failing test");

    set_test_file(
        dir.path(),
        "rename_conflict.rs",
        r#"
#[test]
fn old_name() {
    panic!("still here");
}

#[test]
fn new_name() {
    panic!("new name should not coexist with old one");
}
"#,
    );
    set_status_renames(
        dir.path(),
        &[(
            "test-project::rename_conflict$new_name",
            "test-project::rename_conflict$old_name",
        )],
    );

    let (ok, out) = run_ratchet(dir.path());
    assert!(!ok, "Rename should fail when old name still appears: {out}");
    assert!(
        out.contains("old_name") && out.contains("new_name"),
        "Rename failure should mention both old and new names: {out}"
    );
    dir.pass();
}

#[test]
fn rejects_regression() {
    let dir = TestDir::new();
    create_test_project(dir.path());

    let (ok, _) = run_ratchet_init(dir.path());
    assert!(ok);
    add_gatekeeper(dir.path());
    git_add_commit(dir.path(), "Init ratchet");

    // Add failing test
    fs::write(
        dir.path().join("tests/will_regress.rs"),
        r#"
#[test]
fn fragile_test() {
    panic!("not done");
}
"#,
    )
    .unwrap();
    let (ok, _) = run_ratchet(dir.path());
    assert!(ok);
    git_add_commit(dir.path(), "Add failing test");

    // Make it pass
    fs::write(
        dir.path().join("tests/will_regress.rs"),
        r#"
#[test]
fn fragile_test() {
    assert_eq!(1, 1);
}
"#,
    )
    .unwrap();
    let (ok, _) = run_ratchet(dir.path());
    assert!(ok);
    git_add_commit(dir.path(), "Make test pass");

    // Now break it (regression)
    fs::write(
        dir.path().join("tests/will_regress.rs"),
        r#"
#[test]
fn fragile_test() {
    panic!("broken again");
}
"#,
    )
    .unwrap();
    let (ok, out) = run_ratchet(dir.path());
    assert!(!ok, "Ratchet should reject regression: {out}");
    assert!(
        out.contains("fragile_test"),
        "Should name the regressed test: {out}"
    );
    assert!(
        out.contains("Why:") && out.contains("Problem:") && out.contains("What to do:"),
        "Regression report should be self-documenting: {out}"
    );
    dir.pass();
}

#[test]
fn rejects_disappeared_test() {
    let dir = TestDir::new();
    create_test_project(dir.path());

    let (ok, _) = run_ratchet_init(dir.path());
    assert!(ok);
    add_gatekeeper(dir.path());
    git_add_commit(dir.path(), "Init ratchet");

    // Add and complete a test through the full cycle
    fs::write(
        dir.path().join("tests/temp_test.rs"),
        r#"
#[test]
fn temporary() {
    panic!("wip");
}
"#,
    )
    .unwrap();
    let (ok, _) = run_ratchet(dir.path());
    assert!(ok);
    git_add_commit(dir.path(), "Add failing test");

    fs::write(
        dir.path().join("tests/temp_test.rs"),
        r#"
#[test]
fn temporary() {
    assert!(true);
}
"#,
    )
    .unwrap();
    let (ok, _) = run_ratchet(dir.path());
    assert!(ok);
    git_add_commit(dir.path(), "Make test pass");

    // Now remove the test file without updating status file
    fs::remove_file(dir.path().join("tests/temp_test.rs")).unwrap();
    let (ok, out) = run_ratchet(dir.path());
    assert!(!ok, "Ratchet should reject disappeared test: {out}");
    assert!(
        out.contains("temporary"),
        "Should name the disappeared test: {out}"
    );
    dir.pass();
}

#[test]
fn removal_commit_retires_passing_test_without_persisting_removals() {
    let dir = TestDir::new();
    create_test_project(dir.path());

    let (ok, out) = run_ratchet_init(dir.path());
    assert!(ok, "init should succeed: {out}");
    add_gatekeeper(dir.path());
    git_add_commit(dir.path(), "Init ratchet");

    set_test_file(
        dir.path(),
        "retire_me.rs",
        r#"
#[test]
fn retire_me() {
    panic!("not implemented yet");
}
"#,
    );
    let (ok, out) = run_ratchet(dir.path());
    assert!(ok, "Failing test should be accepted: {out}");
    git_add_commit(dir.path(), "Add failing test");

    set_test_file(
        dir.path(),
        "retire_me.rs",
        r#"
#[test]
fn retire_me() {
    assert!(true);
}
"#,
    );
    let (ok, out) = run_ratchet(dir.path());
    assert!(ok, "Passing test should be accepted: {out}");
    git_add_commit(dir.path(), "Make test pass");

    fs::remove_file(dir.path().join("tests/retire_me.rs")).unwrap();
    set_status_removals(dir.path(), &["test-project::retire_me$retire_me"]);

    let (ok, out) = run_ratchet(dir.path());
    assert!(ok, "Declared removal should succeed: {out}");

    let status = fs::read_to_string(dir.path().join(".test-status.json")).unwrap();
    assert!(
        !status.contains("test-project::retire_me$retire_me"),
        "Removed test should be absent from status: {status}"
    );
    assert!(
        !status.contains("\"removals\""),
        "Removals should not persist in output: {status}"
    );
    dir.pass();
}

#[test]
fn removal_commit_retires_pending_test() {
    let dir = TestDir::new();
    create_test_project(dir.path());

    let (ok, out) = run_ratchet_init(dir.path());
    assert!(ok, "init should succeed: {out}");
    add_gatekeeper(dir.path());
    git_add_commit(dir.path(), "Init ratchet");

    set_test_file(
        dir.path(),
        "retire_pending.rs",
        r#"
#[test]
fn retire_pending() {
    panic!("not implemented yet");
}
"#,
    );
    let (ok, out) = run_ratchet(dir.path());
    assert!(ok, "Failing test should be accepted: {out}");
    git_add_commit(dir.path(), "Add failing test");

    fs::remove_file(dir.path().join("tests/retire_pending.rs")).unwrap();
    set_status_removals(dir.path(), &["test-project::retire_pending$retire_pending"]);

    let (ok, out) = run_ratchet(dir.path());
    assert!(ok, "Declared pending removal should succeed: {out}");

    let status = fs::read_to_string(dir.path().join(".test-status.json")).unwrap();
    assert!(
        !status.contains("test-project::retire_pending$retire_pending"),
        "Removed pending test should be absent from status: {status}"
    );
    dir.pass();
}

#[test]
fn removal_conflict_with_rename_is_rejected() {
    let dir = TestDir::new();
    create_test_project(dir.path());

    let (ok, out) = run_ratchet_init(dir.path());
    assert!(ok, "init should succeed: {out}");
    add_gatekeeper(dir.path());
    git_add_commit(dir.path(), "Init ratchet");

    set_test_file(
        dir.path(),
        "rename_then_remove.rs",
        r#"
#[test]
fn old_name() {
    assert!(true);
}
"#,
    );
    let (ok, out) = run_ratchet(dir.path());
    assert!(!ok, "New passing test should be rejected first: {out}");

    set_test_file(
        dir.path(),
        "rename_then_remove.rs",
        r#"
#[test]
fn old_name() {
    panic!("not implemented yet");
}
"#,
    );
    let (ok, out) = run_ratchet(dir.path());
    assert!(ok, "Failing test should be accepted: {out}");
    git_add_commit(dir.path(), "Add failing test");

    set_test_file(
        dir.path(),
        "rename_then_remove.rs",
        r#"
#[test]
fn old_name() {
    assert!(true);
}
"#,
    );
    let (ok, out) = run_ratchet(dir.path());
    assert!(ok, "Passing test should be accepted: {out}");
    git_add_commit(dir.path(), "Make test pass");

    set_test_file(
        dir.path(),
        "rename_then_remove.rs",
        r#"
#[test]
fn new_name() {
    assert!(true);
}
"#,
    );
    set_status_renames(
        dir.path(),
        &[(
            "test-project::rename_then_remove$new_name",
            "test-project::rename_then_remove$old_name",
        )],
    );
    set_status_removals(dir.path(), &["test-project::rename_then_remove$old_name"]);

    let (ok, out) = run_ratchet(dir.path());
    assert!(!ok, "Rename/removal conflict should fail: {out}");
    assert!(
        out.contains("conflict")
            || out.contains("both")
            || out.contains("rename") && out.contains("remov"),
        "Conflict should explain the rename/removal clash, not just reject parsing: {out}"
    );
    assert!(
        !out.contains("unknown field `removals`"),
        "Conflict should fail in ratchet logic, not while parsing status: {out}"
    );
    dir.pass();
}

#[test]
fn zero_tests_project_succeeds() {
    let dir = TestDir::new();
    create_test_project(dir.path());

    let (ok, out) = run_ratchet_init(dir.path());
    assert!(ok, "Init should succeed: {out}");
    add_gatekeeper(dir.path());
    git_add_commit(dir.path(), "Init ratchet");

    // Only the gatekeeper test exists — should succeed
    let (ok, out) = run_ratchet(dir.path());
    assert!(ok, "Ratchet should succeed with only gatekeeper: {out}");
    dir.pass();
}

#[test]
fn two_new_tests_one_passes_one_fails() {
    let dir = TestDir::new();
    create_test_project(dir.path());

    let (ok, _) = run_ratchet_init(dir.path());
    assert!(ok);
    add_gatekeeper(dir.path());
    git_add_commit(dir.path(), "Init ratchet");

    // Add two tests in same commit — one fails, one passes
    fs::write(
        dir.path().join("tests/two_tests.rs"),
        r#"
#[test]
fn good_test() {
    panic!("properly failing first");
}

#[test]
fn bad_test() {
    assert!(true); // passes immediately — violation
}
"#,
    )
    .unwrap();

    let (ok, out) = run_ratchet(dir.path());
    assert!(!ok, "Should reject the passing test: {out}");
    assert!(out.contains("bad_test"), "Should name bad_test: {out}");
    // good_test should NOT be in the TDD violations (it may appear in nextest
    // output since it fails, which is expected)
    assert!(
        !out.contains("✗ test-project::two_tests$good_test"),
        "good_test should not be flagged as a violation: {out}"
    );
    dir.pass();
}

#[test]
fn rejects_bad_git_history_skipped_pending() {
    // A test that appears as "passing" in the status file without ever
    // having been "pending" in a prior commit should be rejected.
    // This is the core enforcement: you can't squash "add failing test" +
    // "make it pass" into one commit.
    let dir = TestDir::new();
    create_test_project(dir.path());

    // Init ratchet
    let (ok, out) = run_ratchet_init(dir.path());
    assert!(ok, "init should succeed: {out}");
    add_gatekeeper(dir.path());
    git_add_commit(dir.path(), "Init ratchet");

    // Manually write the status file with a test marked as "passing"
    // that was never "pending" — simulating someone who edited the
    // status file by hand or squashed commits.
    fs::write(
        dir.path().join("tests/sneaky.rs"),
        r#"
#[test]
fn sneaky_test() {
    assert_eq!(1 + 1, 2);
}
"#,
    )
    .unwrap();
    fs::write(
        dir.path().join(".test-status.json"),
        r#"{
  "tests": {
    "sneaky_test": "passing",
    "tdd_ratchet_gatekeeper": "passing"
  }
}
"#,
    )
    .unwrap();
    git_add_commit(dir.path(), "Add test as passing without pending");

    // Run ratchet — should reject because history shows sneaky_test
    // appeared as "passing" without a prior "pending" commit
    let (ok, out) = run_ratchet(dir.path());
    assert!(!ok, "Ratchet should reject bad git history: {out}");
    assert!(
        out.contains("sneaky_test"),
        "Should name the test that skipped pending: {out}"
    );
    dir.pass();
}

#[test]
fn stale_rename_mapping_warns_but_does_not_fail() {
    let dir = TestDir::new();
    create_test_project(dir.path());

    let (ok, out) = run_ratchet_init(dir.path());
    assert!(ok, "init should succeed: {out}");
    add_gatekeeper(dir.path());
    git_add_commit(dir.path(), "Init ratchet");

    set_test_file(
        dir.path(),
        "rename_later.rs",
        r#"
#[test]
fn old_name() {
    panic!("not implemented yet");
}
"#,
    );
    let (ok, out) = run_ratchet(dir.path());
    assert!(ok, "Old failing test should be accepted: {out}");
    git_add_commit(dir.path(), "Add failing test");

    set_test_file(
        dir.path(),
        "rename_later.rs",
        r#"
#[test]
fn new_name() {
    panic!("still pending after rename");
}
"#,
    );
    set_status_renames(
        dir.path(),
        &[(
            "test-project::rename_later$new_name",
            "test-project::rename_later$old_name",
        )],
    );
    let (ok, out) = run_ratchet(dir.path());
    assert!(ok, "Rename commit should succeed: {out}");
    git_add_commit(dir.path(), "Rename pending test");

    fs::write(dir.path().join("README.md"), "still here\n").unwrap();
    set_status_renames(
        dir.path(),
        &[(
            "test-project::rename_later$new_name",
            "test-project::rename_later$old_name",
        )],
    );

    let (ok, out) = run_ratchet(dir.path());
    assert!(ok, "Stale rename should only warn: {out}");
    assert!(
        out.contains("stale") || out.contains("remove"),
        "Stale rename should produce a warning: {out}"
    );
    dir.pass();
}

#[test]
fn full_setup_and_tdd_workflow_from_scratch() {
    // Simulate the complete user journey, starting from the README.
    // At every step, the user is guided by tdd-ratchet's error messages.
    let dir = TestDir::new();
    create_test_project(dir.path());

    // Step 1: User tries to run ratchet in a fresh project.
    // With no committed status file yet, the ratchet behaves as a fresh start
    // and fails because there's no gatekeeper test.
    let (ok, _out) = run_ratchet(dir.path());
    assert!(!ok, "Should fail without gatekeeper test");

    // Step 2: User adds gatekeeper test (as instructed by step 1's error).
    fs::write(
        dir.path().join("tests/gatekeeper.rs"),
        r#"
#[test]
fn tdd_ratchet_gatekeeper() {
    if std::env::var("TDD_RATCHET").is_err() {
        panic!(
            "This project uses tdd-ratchet for strict TDD.\n\
             Run `tdd-ratchet` instead of `cargo test`."
        );
    }
}
"#,
    )
    .unwrap();

    // Step 3: Ratchet succeeds. The gatekeeper is special-cased — it's
    // allowed to pass immediately (no pending state required). This creates
    // the first committed-status output for the user to commit.
    let (ok, out) = run_ratchet(dir.path());
    assert!(ok, "Ratchet should accept gatekeeper: {out}");
    git_add_commit(dir.path(), "Add gatekeeper test");

    // Step 4: Write a failing test for feature A.
    fs::write(
        dir.path().join("tests/feature_a.rs"),
        r#"
#[test]
fn feature_a_works() {
    panic!("TODO: implement feature A");
}
"#,
    )
    .unwrap();
    let (ok, out) = run_ratchet(dir.path());
    assert!(ok, "Ratchet should accept new failing test: {out}");
    git_add_commit(dir.path(), "Add failing test for feature A");

    // Step 5: Implement feature A — test now passes, promoted.
    fs::write(
        dir.path().join("tests/feature_a.rs"),
        r#"
#[test]
fn feature_a_works() {
    assert_eq!(2 + 2, 4);
}
"#,
    )
    .unwrap();
    let (ok, out) = run_ratchet(dir.path());
    assert!(ok, "Ratchet should promote feature_a to passing: {out}");
    git_add_commit(dir.path(), "Implement feature A");

    // Step 6: Second feature — same cycle.
    fs::write(
        dir.path().join("tests/feature_b.rs"),
        r#"
#[test]
fn feature_b_works() {
    panic!("TODO: implement feature B");
}
"#,
    )
    .unwrap();
    let (ok, out) = run_ratchet(dir.path());
    assert!(ok, "Ratchet should accept second failing test: {out}");
    git_add_commit(dir.path(), "Add failing test for feature B");

    // Step 7: Implement feature B.
    fs::write(
        dir.path().join("tests/feature_b.rs"),
        r#"
#[test]
fn feature_b_works() {
    assert!(true);
}
"#,
    )
    .unwrap();
    let (ok, out) = run_ratchet(dir.path());
    assert!(ok, "Ratchet should promote feature_b to passing: {out}");
    git_add_commit(dir.path(), "Implement feature B");

    // Verify final status file has both tests as passing (full nextest names)
    let status_content = fs::read_to_string(dir.path().join(".test-status.json")).unwrap();
    assert!(
        status_content.contains("feature_a_works") && status_content.contains("\"passing\""),
        "feature_a should be passing: {status_content}"
    );
    assert!(
        status_content.contains("feature_b_works") && status_content.contains("\"passing\""),
        "feature_b should be passing: {status_content}"
    );
    dir.pass();
}

#[test]
fn non_test_checks_in_the_ledger_survive_a_run() {
    let dir = TestDir::new();
    create_test_project(dir.path());
    add_gatekeeper(dir.path());
    let (ok, out) = run_ratchet_init(dir.path());
    assert!(ok, "init should succeed: {out}");

    let ledger_path = dir.path().join(".test-status.json");
    let read_ledger = || -> serde_json::Value {
        serde_json::from_str(&fs::read_to_string(&ledger_path).unwrap()).unwrap()
    };
    let mut ledger = read_ledger();
    ledger["checks"] = serde_json::json!({"clippy": "passing", "fmt": "pending"});
    fs::write(&ledger_path, ledger.to_string()).unwrap();
    git_add_commit(dir.path(), "Adopt with checks");

    let (ok, out) = run_ratchet(dir.path());
    assert!(ok, "the run should succeed: {out}");
    assert_eq!(read_ledger()["checks"], ledger["checks"]);
    dir.pass();
}

#[test]
fn a_first_run_before_adoption_leads_to_a_working_init() {
    let dir = TestDir::new();
    create_test_project(dir.path());
    add_gatekeeper(dir.path());
    set_test_file(
        dir.path(),
        "existing.rs",
        "#[test]\nfn already_works() {}\n",
    );
    git_add_commit(dir.path(), "An existing project");

    let (ok, out) = run_ratchet(dir.path());
    assert!(!ok, "an unadopted passing test is new: {out}");
    assert!(
        out.contains("cargo ratchet --init"),
        "an existing project should be sent to adoption, not told to break its tests: {out}"
    );

    let (ok, out) = run_ratchet_init(dir.path());
    assert!(
        !ok,
        "init must not overwrite a file it did not write: {out}"
    );
    assert!(
        out.contains("not committed") && out.contains("delete"),
        "init should say that the file is only a preview, and what to do with it: {out}"
    );

    fs::remove_file(dir.path().join(".test-status.json")).unwrap();
    let (ok, out) = run_ratchet_init(dir.path());
    assert!(ok, "following the advice should work: {out}");
    dir.pass();
}

#[test]
fn running_in_a_subdirectory_names_the_repository_root() {
    let dir = TestDir::new();
    create_test_project(dir.path());

    let (ok, out) = run_ratchet(&dir.path().join("src"));
    assert!(!ok, "the ledger belongs to the repository root: {out}");
    let root = dir.path().canonicalize().unwrap();
    assert!(
        out.contains(&format!("repository root, {}", root.display()))
            && !out.contains("not a git repository"),
        "{out}"
    );
    dir.pass();
}

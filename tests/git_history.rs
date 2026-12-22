// tests/git_history.rs
//
// Story 5 (enforcement): Verify via git history that no test skipped pending state.

mod common;

use common::TestDir;
use std::fs;
use std::path::Path;
use std::process::Command;

use tdd_ratchet::history::{
    HistorySnapshot, HistoryViolation, check_history, check_history_snapshots,
};
use tdd_ratchet::status::StatusFile;

fn git(dir: &Path, args: &[&str]) {
    let out = Command::new("git")
        .args(args)
        .current_dir(dir)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("HOME", dir)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "git {:?} failed: {}",
        args,
        String::from_utf8_lossy(&out.stderr)
    );
}

fn init_repo(dir: &Path) {
    git(dir, &["init"]);
    git(dir, &["config", "user.email", "test@test.com"]);
    git(dir, &["config", "user.name", "Test"]);
}

fn write_status(dir: &Path, json: &str) {
    fs::write(dir.join(".test-status.json"), json).unwrap();
}

fn commit(dir: &Path, msg: &str) {
    git(dir, &["add", "-A"]);
    git(dir, &["commit", "-m", msg, "--allow-empty"]);
}

#[test]
fn test_appeared_as_pending_then_passing_is_ok() {
    let dir = TestDir::new();
    init_repo(dir.path());

    // Commit 1: test appears as pending
    write_status(dir.path(), r#"{"tests":{"my_test":"pending"}}"#);
    commit(dir.path(), "Add pending test");

    // Commit 2: test promoted to passing
    write_status(dir.path(), r#"{"tests":{"my_test":"passing"}}"#);
    commit(dir.path(), "Test now passes");

    let violations = check_history(dir.path()).unwrap();
    assert!(violations.is_empty(), "Should be ok: {violations:?}");
    dir.pass();
}

#[test]
fn first_committed_snapshot_is_the_only_adoption() {
    let dir = TestDir::new();
    init_repo(dir.path());

    // The first committed status snapshot is the one trusted adoption point.
    write_status(dir.path(), r#"{"tests":{"existing":"passing"}}"#);
    commit(dir.path(), "First status snapshot");

    // A test first passing in a later snapshot without a prior pending must
    // still be flagged.
    write_status(
        dir.path(),
        r#"{"tests":{"existing":"passing","cheater":"passing"}}"#,
    );
    commit(dir.path(), "Add cheater after first snapshot");

    let violations = check_history(dir.path()).unwrap();
    assert!(
        !violations.iter().any(
            |v| matches!(v, HistoryViolation::SkippedPending { test, .. } if test == "existing")
        ),
        "First-snapshot test should be trusted in bootstrap: {violations:?}"
    );
    assert!(
        violations.iter().any(
            |v| matches!(v, HistoryViolation::SkippedPending { test, .. } if test == "cheater")
        ),
        "Test first passing after the first snapshot should be flagged: {violations:?}"
    );
    dir.pass();
}

#[test]
fn test_pending_for_multiple_commits_then_passing_is_ok() {
    let dir = TestDir::new();
    init_repo(dir.path());

    write_status(dir.path(), r#"{"tests":{"slow_test":"pending"}}"#);
    commit(dir.path(), "Add pending test");

    // Another commit, still pending
    fs::write(dir.path().join("notes.txt"), "wip").unwrap();
    commit(dir.path(), "Work in progress");

    write_status(dir.path(), r#"{"tests":{"slow_test":"passing"}}"#);
    commit(dir.path(), "Test now passes");

    let violations = check_history(dir.path()).unwrap();
    assert!(violations.is_empty(), "Should be ok: {violations:?}");
    dir.pass();
}

#[test]
fn pending_on_a_sibling_branch_does_not_authorize_passing() {
    let snapshot = |commit: &str, parents: &[&str], status: &str| HistorySnapshot {
        commit: commit.to_string(),
        parents: parents.iter().map(|parent| (*parent).to_string()).collect(),
        status: serde_json::from_str::<StatusFile>(status).unwrap(),
        removals: Default::default(),
    };
    let snapshots = vec![
        snapshot("adoption", &[], r#"{"tests":{"existing":"passing"}}"#),
        snapshot(
            "red-sibling",
            &["adoption"],
            r#"{"tests":{"existing":"passing","shared_test":"pending"}}"#,
        ),
        snapshot(
            "invalid-green",
            &["adoption"],
            r#"{"tests":{"existing":"passing","shared_test":"passing"}}"#,
        ),
        snapshot(
            "merge",
            &["invalid-green", "red-sibling"],
            r#"{"tests":{"existing":"passing","shared_test":"passing"}}"#,
        ),
    ];

    let violations = check_history_snapshots(&snapshots);
    assert!(
        violations.iter().any(
            |violation| matches!(violation, HistoryViolation::SkippedPending { test, commit }
                if test == "shared_test" && commit == "invalid-green")
        ),
        "a pending state must be an ancestor of the passing transition: {violations:?}"
    );
}

#[test]
fn no_status_file_in_history_is_ok() {
    let dir = TestDir::new();
    init_repo(dir.path());

    fs::write(dir.path().join("README.md"), "hello").unwrap();
    commit(dir.path(), "Initial");

    let violations = check_history(dir.path()).unwrap();
    assert!(violations.is_empty());
    dir.pass();
}

#[test]
fn status_file_deletion_after_adoption_is_rejected() {
    let dir = TestDir::new();
    init_repo(dir.path());

    write_status(dir.path(), r#"{"tests":{"existing":"passing"}}"#);
    commit(dir.path(), "Adopt the ledger");

    fs::remove_file(dir.path().join(".test-status.json")).unwrap();
    commit(dir.path(), "Delete the ledger");

    let violations = check_history(dir.path()).unwrap();
    assert!(
        !violations.is_empty(),
        "Deleting the ledger after adoption must remain a history violation"
    );
    dir.pass();
}

#[test]
fn reinitialising_after_deletion_is_not_a_new_adoption() {
    let dir = TestDir::new();
    init_repo(dir.path());

    write_status(dir.path(), r#"{"tests":{"existing":"passing"}}"#);
    commit(dir.path(), "Adopt the ledger");

    fs::remove_file(dir.path().join(".test-status.json")).unwrap();
    commit(dir.path(), "Delete the ledger");

    write_status(dir.path(), r#"{"tests":{"existing":"passing"}}"#);
    commit(dir.path(), "Reinitialise the ledger");

    let violations = check_history(dir.path()).unwrap();
    assert!(
        !violations.is_empty(),
        "Recreating the same ledger must not hide the intervening deletion"
    );
    dir.pass();
}

#[test]
fn committed_passing_to_pending_rewrite_is_rejected() {
    let dir = TestDir::new();
    init_repo(dir.path());

    write_status(dir.path(), r#"{"tests":{"existing":"passing"}}"#);
    commit(dir.path(), "Adopt the ledger");

    write_status(dir.path(), r#"{"tests":{"existing":"pending"}}"#);
    commit(dir.path(), "Rewrite passing as pending");

    let violations = check_history(dir.path()).unwrap();
    assert!(
        !violations.is_empty(),
        "Committed passing-to-pending edits must not repair history"
    );
    dir.pass();
}

#[test]
fn removing_a_skipped_pending_violation_does_not_repair_history() {
    let dir = TestDir::new();
    init_repo(dir.path());

    write_status(dir.path(), r#"{"tests":{"existing":"passing"}}"#);
    commit(dir.path(), "Adopt the ledger");

    write_status(
        dir.path(),
        r#"{"tests":{"existing":"passing","cheater":"passing"}}"#,
    );
    commit(dir.path(), "Skip the pending state");

    write_status(dir.path(), r#"{"tests":{"existing":"passing"}}"#);
    commit(dir.path(), "Try to erase the violation");

    let violations = check_history(dir.path()).unwrap();
    assert!(
        violations.iter().any(
            |violation| matches!(violation, HistoryViolation::SkippedPending { test, .. } if test == "cheater")
        ),
        "A bad committed transition must remain bad until history is rewritten: {violations:?}"
    );
    dir.pass();
}

#[test]
fn committed_rename_bridges_history_identity() {
    let dir = TestDir::new();
    init_repo(dir.path());

    write_status(
        dir.path(),
        r#"{"tests":{"old_test":"pending","tdd_ratchet_gatekeeper":"passing"}}"#,
    );
    commit(dir.path(), "Add pending test");

    write_status(
        dir.path(),
        r#"{"tests":{"new_test":"passing","tdd_ratchet_gatekeeper":"passing"},"renames":{"new_test":"old_test"}}"#,
    );
    commit(dir.path(), "Rename and pass test");

    let violations = check_history(dir.path()).unwrap();
    assert!(
        !violations.iter().any(
            |v| matches!(v, HistoryViolation::SkippedPending { test, .. } if test == "new_test")
        ),
        "Committed rename should bridge history for new_test: {violations:?}"
    );
    dir.pass();
}

#[test]
fn historical_snapshots_ignore_unknown_top_level_fields() {
    let dir = TestDir::new();
    init_repo(dir.path());

    write_status(
        dir.path(),
        r#"{"tests":{"legacy":"passing"},"baseline":"0123456789abcdef0123456789abcdef01234567","future_field":{"note":"keep going"}}"#,
    );
    commit(dir.path(), "Add legacy status snapshot");

    let violations = check_history(dir.path()).unwrap();
    assert!(
        violations.is_empty(),
        "Historical unknown fields should be ignored: {violations:?}"
    );
    dir.pass();
}

#[test]
fn removed_tests_stop_participating_in_history_checks() {
    let dir = TestDir::new();
    init_repo(dir.path());

    write_status(dir.path(), r#"{"tests":{"retired_test":"passing"}}"#);
    commit(dir.path(), "Track retired test as passing");

    write_status(dir.path(), r#"{"tests":{}}"#);
    commit(dir.path(), "Remove retired test from status file");

    let violations = check_history(dir.path()).unwrap();
    assert!(
        violations.is_empty(),
        "Tests removed from the latest status file should stop affecting history checks: {violations:?}"
    );
    dir.pass();
}

#[test]
fn tests_in_adoption_snapshot_are_trusted() {
    let dir = TestDir::new();
    init_repo(dir.path());

    write_status(
        dir.path(),
        r#"{"tests":{"early":"passing","adopted":"passing"}}"#,
    );
    commit(dir.path(), "First and only adoption snapshot");

    let violations = check_history(dir.path()).unwrap();
    assert!(
        !violations.iter().any(
            |v| matches!(v, HistoryViolation::SkippedPending { test, .. } if test == "adopted")
        ),
        "Tests in the adoption snapshot should be trusted: {violations:?}"
    );
    dir.pass();
}

#[test]
fn test_first_passing_after_adoption_snapshot_is_flagged() {
    let dir = TestDir::new();
    init_repo(dir.path());

    write_status(
        dir.path(),
        r#"{"tests":{"early":"passing","adopted":"passing"}}"#,
    );
    commit(dir.path(), "First and only adoption snapshot");

    // A brand-new test appears passing AFTER the adoption snapshot
    // with no prior pending — this must be flagged.
    write_status(
        dir.path(),
        r#"{"tests":{"early":"passing","adopted":"passing","late_cheater":"passing"}}"#,
    );
    commit(dir.path(), "Add late cheater");

    let violations = check_history(dir.path()).unwrap();
    assert!(
        !violations.iter().any(
            |v| matches!(v, HistoryViolation::SkippedPending { test, .. } if test == "adopted")
        ),
        "Adoption-snapshot test should stay trusted: {violations:?}"
    );
    assert!(
        violations.iter().any(
            |v| matches!(v, HistoryViolation::SkippedPending { test, .. } if test == "late_cheater")
        ),
        "Test first passing after the adoption snapshot should be flagged: {violations:?}"
    );
    dir.pass();
}

#[test]
fn only_the_gatekeeper_itself_may_enter_history_passing() {
    let dir = TestDir::new();
    init_repo(dir.path());

    write_status(dir.path(), r#"{"tests":{}}"#);
    commit(dir.path(), "Adopt the ledger");
    write_status(
        dir.path(),
        r#"{"tests":{"a::a$x_tdd_ratchet_gatekeeper":"passing","a::a$tdd_ratchet_gatekeeper":"passing"}}"#,
    );
    commit(dir.path(), "Add two passing tests");

    let violations = check_history(dir.path()).unwrap();
    assert!(
        matches!(
            violations.as_slice(),
            [HistoryViolation::SkippedPending { test, .. }] if test == "a::a$x_tdd_ratchet_gatekeeper"
        ),
        "{violations:?}"
    );
    dir.pass();
}

#[test]
fn a_name_given_up_by_a_recorded_instruction_can_be_used_by_a_new_test() {
    let dir = TestDir::new();
    init_repo(dir.path());

    write_status(
        dir.path(),
        r#"{"tests":{"retired":"passing","renamed":"passing"}}"#,
    );
    commit(dir.path(), "Adopt the ledger");

    fs::write(
        dir.path().join(".tdd-ratchet.json"),
        r#"{"renames":{"new_name":"renamed"},"removals":["retired"]}"#,
    )
    .unwrap();
    write_status(
        dir.path(),
        r#"{"tests":{"new_name":"passing"},"renames":{"new_name":"renamed"}}"#,
    );
    commit(dir.path(), "Retire one test and rename the other");
    fs::remove_file(dir.path().join(".tdd-ratchet.json")).unwrap();
    write_status(dir.path(), r#"{"tests":{"new_name":"passing"}}"#);
    commit(dir.path(), "Clear the instructions");

    write_status(
        dir.path(),
        r#"{"tests":{"new_name":"passing","retired":"pending","renamed":"pending"}}"#,
    );
    commit(dir.path(), "Record new failing tests under the old names");

    let violations = check_history(dir.path()).unwrap();
    assert!(
        violations.is_empty(),
        "A new test that fails first is not a rewrite of the test that had its name: {violations:?}"
    );

    write_status(
        dir.path(),
        r#"{"tests":{"new_name":"pending","retired":"pending","renamed":"pending"}}"#,
    );
    commit(dir.path(), "Downgrade the renamed test");
    let violations = check_history(dir.path()).unwrap();
    assert!(
        matches!(
            violations.as_slice(),
            [HistoryViolation::StateRewritten { test, .. }] if test == "new_name"
        ),
        "A renamed test keeps its own history: {violations:?}"
    );
    dir.pass();
}

/// Adopts, then downgrades a test: a violation only the full history shows.
fn repo_with_a_violation_in_its_past(dir: &Path) {
    init_repo(dir);
    git(dir, &["config", "uploadpack.allowFilter", "true"]);
    write_status(dir, r#"{"tests":{"existing":"passing"}}"#);
    commit(dir, "Adopt the ledger");
    write_status(dir, r#"{"tests":{"existing":"pending"}}"#);
    commit(dir, "Rewrite passing as pending");
}

fn clone(dir: &Path, option: &str) {
    git(
        dir,
        &[
            "clone",
            option,
            &format!("file://{}/source", dir.display()),
            "clone",
        ],
    );
}

#[test]
fn a_shallow_clone_is_refused_instead_of_passing_unchecked() {
    let dir = TestDir::new();
    let (source, cloned) = (dir.path().join("source"), dir.path().join("clone"));
    fs::create_dir(&source).unwrap();
    repo_with_a_violation_in_its_past(&source);
    clone(dir.path(), "--depth=1");

    let error = check_history(&cloned)
        .expect_err("a cut-off history hides its violations")
        .to_string();
    assert!(error.contains("git fetch --unshallow"), "{error}");

    git(&cloned, &["fetch", "--unshallow"]);
    assert_eq!(check_history(&cloned).unwrap().len(), 1);
    dir.pass();
}

#[test]
fn a_partial_clone_says_how_to_get_the_missing_ledger_versions() {
    let dir = TestDir::new();
    let (source, cloned) = (dir.path().join("source"), dir.path().join("clone"));
    fs::create_dir(&source).unwrap();
    repo_with_a_violation_in_its_past(&source);
    clone(dir.path(), "--filter=blob:none");

    let error = check_history(&cloned).unwrap_err().to_string();
    assert!(error.contains("git fetch --refetch --no-filter"), "{error}");

    git(&cloned, &["fetch", "--refetch", "--no-filter"]);
    assert_eq!(check_history(&cloned).unwrap().len(), 1);
    dir.pass();
}

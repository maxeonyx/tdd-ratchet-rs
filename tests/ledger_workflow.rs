mod common;

use common::TestDir;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::{Command, Output, Stdio};

#[test]
fn privileged_ledger_workflow_enforces_the_writer_boundary() {
    let workflow = fs::read_to_string(".github/workflows/ledger.yml")
        .expect("a trusted ledger writer workflow must exist");

    assert!(
        workflow.contains("pull_request_target:"),
        "the writer workflow must come from trusted base-branch code"
    );
    assert!(
        workflow.contains("github.actor != 'github-actions[bot]'"),
        "bot-authored status commits must not start an infinite writer loop"
    );
    assert!(
        workflow.contains("contents: read") && workflow.contains("contents: write"),
        "untrusted test execution and the isolated writer need different token permissions"
    );
    assert!(
        workflow.contains("persist-credentials: false"),
        "the job that runs pull-request code must not retain write credentials"
    );
    assert!(
        workflow.contains("verification.verified")
            && workflow.contains("github-actions[bot]")
            && workflow.contains(".test-status.json"),
        "ordinary pull-request commits that edit the ledger must be rejected"
    );
    assert!(
        workflow.contains("actions/upload-artifact")
            && workflow.contains("actions/download-artifact")
            && workflow.contains("repos/$REPOSITORY/contents/.test-status.json"),
        "the isolated writer must commit exactly the ratchet-produced artifact through the Contents API"
    );
}

#[test]
fn validator_recognizes_the_signed_git_data_api_writer_identity() {
    let workflow = fs::read_to_string(".github/workflows/ledger.yml").unwrap();

    assert!(
        workflow.contains(".author.login')\" = 'github-actions[bot]'")
            && workflow.contains(".committer.login')\" = 'web-flow'"),
        "GitHub records Git Data API commits with the Actions bot as author and web-flow as signed committer"
    );
}

#[test]
fn proposed_ledger_upload_includes_hidden_files() {
    let workflow = fs::read_to_string(".github/workflows/ledger.yml").unwrap();

    assert!(
        workflow.contains(
            "path: pull-request/.test-status.json\n          if-no-files-found: error\n          include-hidden-files: true"
        ),
        "artifact upload excludes the dotfile ledger unless hidden files are explicitly included"
    );
}

#[test]
fn validator_builds_the_ratchet_from_base_controlled_source() {
    let workflow = fs::read_to_string(".github/workflows/ledger.yml").unwrap();

    assert!(
        workflow.contains("ref: ${{ github.event.pull_request.base.sha }}")
            && workflow.contains("path: trusted-ratchet-source")
            && workflow.contains("--manifest-path trusted-ratchet-source/Cargo.toml"),
        "the enforcing binary must be built from reviewed base-branch source"
    );
    assert!(
        workflow.contains("path: pull-request")
            && workflow.contains("../trusted-ratchet-source/target/release/cargo-ratchet"),
        "the base-controlled ratchet must execute against a separate pull-request checkout"
    );
}

#[test]
fn writer_semantically_revalidates_untrusted_artifact() {
    let workflow = fs::read_to_string(".github/workflows/ledger.yml").unwrap();

    assert!(
        workflow.contains("previous-ledger.json")
            && workflow.contains("instructions.json")
            && workflow.contains("semantic ledger transition"),
        "the writer must compare the artifact with trusted HEAD state and declared instructions"
    );
    assert!(
        workflow.contains("new tests must enter pending")
            && workflow.contains("passing tests cannot be downgraded")
            && workflow.contains("removed tests require an instruction"),
        "shape validation alone cannot establish a trusted state transition"
    );
}

#[test]
fn writer_serializes_runs_and_commits_against_verified_head() {
    let workflow = fs::read_to_string(".github/workflows/ledger.yml").unwrap();

    assert!(
        workflow.contains("group: ledger-pr-${{ github.event.pull_request.number }}"),
        "runs for one pull request must be serialized"
    );
    assert!(
        workflow.contains("git/commits")
            && workflow.contains("parents: [$head_sha]")
            && workflow.contains("git/refs/heads/$HEAD_REF")
            && workflow.contains("force=false"),
        "the status commit must use the verified PR head as its parent and reject stale ref updates"
    );
}

/// The shell script of a workflow step, as the runner would get it.
fn step_script(step: &str) -> String {
    let workflow = fs::read_to_string(".github/workflows/ledger.yml").unwrap();
    let (_, after_name) = workflow
        .split_once(&format!("- name: {step}\n"))
        .unwrap_or_else(|| panic!("the workflow has no step `{step}`"));
    let (_, script) = after_name.split_once("        run: |\n").unwrap();
    script
        .lines()
        .map_while(|line| match line {
            "" => Some("\n".to_string()),
            _ => line
                .strip_prefix("          ")
                .map(|line| format!("{line}\n")),
        })
        .collect()
}

/// Runs a step's script as the runner does, with `gh` answered by `gh_stub`.
fn run_step(dir: &Path, step: &str, gh_stub: &str, env: &[(&str, &str)]) -> Output {
    let bin = dir.join("stub-bin");
    fs::create_dir_all(&bin).unwrap();
    fs::write(bin.join("gh"), format!("#!/usr/bin/env bash\n{gh_stub}")).unwrap();
    fs::set_permissions(bin.join("gh"), fs::Permissions::from_mode(0o755)).unwrap();

    let path = format!("{}:{}", bin.display(), std::env::var("PATH").unwrap());
    Command::new("bash")
        .args(["--noprofile", "--norc", "-eo", "pipefail", "-c"])
        .arg(step_script(step))
        .current_dir(dir)
        .envs(env.iter().copied())
        .env("PATH", path)
        .env("REPOSITORY", "owner/repo")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("HOME", dir)
        .stdin(Stdio::null())
        .output()
        .unwrap()
}

fn git(dir: &Path, args: &[&str]) -> String {
    let output = Command::new("git")
        .args(["-c", "user.name=Test", "-c", "user.email=test@test.com"])
        .args(args)
        .current_dir(dir)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("HOME", dir)
        .output()
        .unwrap();
    assert!(output.status.success(), "git {args:?}: {output:?}");
    String::from_utf8(output.stdout).unwrap().trim().to_string()
}

fn commit_ledger(dir: &Path, tests: &str) {
    fs::write(
        dir.join(".test-status.json"),
        format!(r#"{{"tests":{tests}}}"#),
    )
    .unwrap();
    git(dir, &["add", ".test-status.json"]);
    git(dir, &["commit", "-m", "Record the ledger"]);
}

#[test]
fn validator_rejects_ledger_edits_made_in_a_merge_commit() {
    let dir = TestDir::new();
    let repo = dir.path();
    git(repo, &["init", "-b", "main"]);
    git(repo, &["remote", "add", "origin", "."]);
    commit_ledger(repo, r#"{"old":"passing","kept":"passing"}"#);
    git(repo, &["checkout", "-b", "feature"]);
    commit_ledger(
        repo,
        r#"{"old":"passing","kept":"passing","ours":"pending"}"#,
    );
    git(repo, &["checkout", "main"]);
    commit_ledger(repo, r#"{"kept":"passing","theirs":"pending"}"#);
    let base = git(repo, &["rev-parse", "HEAD"]);

    let validate_merge_with = |tests: &str| {
        git(repo, &["checkout", "--detach", "feature"]);
        git(repo, &["merge", "--no-commit", "-s", "ours", "main"]);
        commit_ledger(repo, tests);
        let every_ledger_commit_is_the_bots = r#"case "$*" in
              *verification.verified*) echo true ;;
              *author.login*) echo 'github-actions[bot]' ;;
              *committer.login*) echo web-flow ;;
            esac"#;
        run_step(
            repo,
            "Reject ordinary ledger edits",
            every_ledger_commit_is_the_bots,
            &[
                ("BASE_SHA", &base),
                ("HEAD_SHA", &git(repo, &["rev-parse", "HEAD"])),
            ],
        )
    };

    let combined = validate_merge_with(r#"{"kept":"passing","ours":"pending","theirs":"pending"}"#);
    assert!(
        combined.status.success(),
        "a merge that combines both sides is honest: {combined:?}"
    );
    for (edit, tests) in [
        (
            "invents a pending test",
            r#"{"kept":"passing","ours":"pending","theirs":"pending","cheat":"pending"}"#,
        ),
        (
            "promotes a test",
            r#"{"kept":"passing","ours":"passing","theirs":"pending"}"#,
        ),
        ("drops a test", r#"{"ours":"pending","theirs":"pending"}"#),
    ] {
        let output = validate_merge_with(tests);
        assert!(
            !output.status.success(),
            "a merge that {edit} edits the ledger: {output:?}"
        );
    }
    dir.pass();
}

/// Runs the privileged step over two ledgers; `Some` is the ref update it sent.
fn write_ledger(previous: &str, next: &str, head_ref: &str) -> Option<String> {
    let dir = TestDir::new();
    fs::create_dir(dir.path().join("ledger-output")).unwrap();
    fs::write(dir.path().join("ledger-output/.test-status.json"), next).unwrap();
    fs::write(dir.path().join("previous.json"), previous).unwrap();

    let github = r#"case "$*" in
          "pr view"*) echo "$HEAD_SHA" ;;
          *contents/.test-status.json*) base64 -w0 previous.json ;;
          *contents/*) exit 1 ;;
          *"-X PATCH"*) echo "$*" >patched ;;
          *) cat >/dev/null; echo 0123456789 ;;
        esac"#;
    let output = run_step(
        dir.path(),
        "Validate and commit only the ledger",
        github,
        &[
            ("HEAD_REF", head_ref),
            ("HEAD_SHA", "abc"),
            ("PR_NUMBER", "1"),
        ],
    );
    let patched = fs::read_to_string(dir.path().join("patched")).ok();
    assert_eq!(output.status.success(), patched.is_some(), "{output:?}");
    dir.pass();
    patched
}

#[test]
fn writer_updates_the_pull_requests_own_branch_whatever_its_name() {
    let ledger = r#"{"tests":{"a":"pending"}}"#;
    for (branch, path) in [
        ("feature/a", "git/refs/heads/feature/a "),
        // Unescaped, everything from the `#` is dropped and `main` moves.
        ("main#1", "git/refs/heads/main%231 "),
        ("ma%69n", "git/refs/heads/ma%2569n "),
    ] {
        let update = write_ledger(ledger, ledger, branch).expect("a valid ledger is written");
        assert!(update.contains(path), "{branch}: {update}");
    }
}

#[test]
fn writer_lets_only_the_gatekeeper_itself_start_out_passing() {
    let previous = r#"{"tests":{}}"#;
    let gatekeeper = r#"{"tests":{"a::b$tests::tdd_ratchet_gatekeeper":"passing"}}"#;
    let feature = r#"{"tests":{"a::b$feature_tdd_ratchet_gatekeeper":"passing"}}"#;

    assert!(write_ledger(previous, gatekeeper, "feature").is_some());
    assert_eq!(write_ledger(previous, feature, "feature"), None);
}

#[test]
fn writer_rejects_changed_checks() {
    let previous = r#"{"tests":{},"checks":{"clippy":"pending"}}"#;

    assert!(write_ledger(previous, previous, "feature").is_some());
    let promoted = r#"{"tests":{},"checks":{"clippy":"passing"}}"#;
    assert_eq!(write_ledger(previous, promoted, "feature"), None);
}

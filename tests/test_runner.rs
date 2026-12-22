// tests/test_runner.rs
//
// Stories 2, 3: The ratchet invokes cargo nextest and parses per-test results
// from libtest-json structured output.

use std::collections::BTreeSet;
use std::io;
use std::path::Path;
use std::process::Command;
use tdd_ratchet::runner::{
    CommandExecutor, CommandOutput, NextestError, TestOutcome, TestResult, nextest_command,
    parse_nextest_output, run_nextest_with_executor,
};

struct FakeExecutor {
    output: Option<CommandOutput>,
}

impl CommandExecutor for FakeExecutor {
    fn output(&mut self, _command: &mut Command) -> io::Result<CommandOutput> {
        Ok(self.output.take().expect("fake output should exist"))
    }
}

#[test]
fn failed_nextest_status_preserves_process_evidence() {
    let expected = CommandOutput {
        success: false,
        code: Some(101),
        status: "exit status: 101".into(),
        stdout: "partial structured output\n".into(),
        stderr: "error: could not find Cargo.toml\n".into(),
    };
    let mut executor = FakeExecutor {
        output: Some(expected.clone()),
    };

    let error = run_nextest_with_executor(Path::new("."), &mut executor)
        .expect_err("a failed test runner must not become an empty successful run");

    assert_eq!(
        error.to_string(),
        "`cargo nextest` failed (exit status: 101)\npartial structured output\nerror: could not find Cargo.toml\n"
    );
    match error {
        NextestError::Failed(output) => assert_eq!(output, expected),
        other => panic!("expected failed process evidence, got {other:?}"),
    }

    for code in [4, 100] {
        let mut executor = FakeExecutor {
            output: Some(CommandOutput {
                success: false,
                code: Some(code),
                status: format!("exit status: {code}"),
                stdout: String::new(),
                stderr: String::new(),
            }),
        };
        run_nextest_with_executor(Path::new("."), &mut executor)
            .unwrap_or_else(|error| panic!("nextest code {code} completed a test run: {error}"));
    }
}

#[test]
fn git_repository_environment_is_removed_from_nextest_command() {
    let command = nextest_command(Path::new("."));
    let removed: BTreeSet<_> = command
        .get_envs()
        .filter_map(|(name, value)| value.is_none().then(|| name.to_string_lossy().into_owned()))
        .collect();

    for name in [
        "GIT_DIR",
        "GIT_WORK_TREE",
        "GIT_INDEX_FILE",
        "GIT_PREFIX",
        "GIT_COMMON_DIR",
        "GIT_NAMESPACE",
        "GIT_OBJECT_DIRECTORY",
        "GIT_ALTERNATE_OBJECT_DIRECTORIES",
    ] {
        assert!(
            removed.contains(name),
            "{name} should be removed: {removed:?}"
        );
    }
}

#[test]
fn parses_mixed_pass_and_fail() {
    let output = r#"{"type":"suite","event":"started","test_count":3}
{"type":"test","event":"started","name":"my-crate::tests$test_one"}
{"type":"test","event":"ok","name":"my-crate::tests$test_one","exec_time":0.001}
{"type":"test","event":"started","name":"my-crate::tests$test_two"}
{"type":"test","event":"failed","name":"my-crate::tests$test_two","exec_time":0.002,"stdout":"assertion failed"}
{"type":"test","event":"started","name":"my-crate::tests$test_three"}
{"type":"test","event":"ok","name":"my-crate::tests$test_three","exec_time":0.001}
{"type":"suite","event":"failed","passed":2,"failed":1,"ignored":0,"measured":0,"filtered_out":0,"exec_time":0.004}
"#;
    let results = parse_nextest_output(output);
    assert_eq!(results.len(), 3);
    assert_eq!(
        results[0],
        TestResult {
            name: "my-crate::tests$test_one".into(),
            outcome: TestOutcome::Passed
        }
    );
    assert_eq!(
        results[1],
        TestResult {
            name: "my-crate::tests$test_two".into(),
            outcome: TestOutcome::Failed
        }
    );
    assert_eq!(
        results[2],
        TestResult {
            name: "my-crate::tests$test_three".into(),
            outcome: TestOutcome::Passed
        }
    );
}

#[test]
fn parses_all_passing() {
    let output = r#"{"type":"suite","event":"started","test_count":2}
{"type":"test","event":"started","name":"my-crate::lib$alpha"}
{"type":"test","event":"ok","name":"my-crate::lib$alpha","exec_time":0.001}
{"type":"test","event":"started","name":"my-crate::lib$beta"}
{"type":"test","event":"ok","name":"my-crate::lib$beta","exec_time":0.001}
{"type":"suite","event":"ok","passed":2,"failed":0,"ignored":0,"measured":0,"filtered_out":0,"exec_time":0.002}
"#;
    let results = parse_nextest_output(output);
    assert_eq!(results.len(), 2);
    assert!(results.iter().all(|r| r.outcome == TestOutcome::Passed));
}

#[test]
fn parses_deeply_nested_module_names() {
    let output = r#"{"type":"suite","event":"started","test_count":1}
{"type":"test","event":"started","name":"my-crate::lib$a::b::c::d::deep_test"}
{"type":"test","event":"ok","name":"my-crate::lib$a::b::c::d::deep_test","exec_time":0.001}
{"type":"suite","event":"ok","passed":1,"failed":0,"ignored":0,"measured":0,"filtered_out":0,"exec_time":0.001}
"#;
    let results = parse_nextest_output(output);
    assert_eq!(results.len(), 1);
    assert_eq!(results[0].name, "my-crate::lib$a::b::c::d::deep_test");
}

#[test]
fn no_tests_returns_empty() {
    let output = r#"{"type":"suite","event":"started","test_count":0}
{"type":"suite","event":"ok","passed":0,"failed":0,"ignored":0,"measured":0,"filtered_out":0,"exec_time":0.0}
"#;
    let results = parse_nextest_output(output);
    assert!(results.is_empty());
}

#[test]
fn ignored_tests_are_tracked_as_ignored() {
    let output = r#"{"type":"suite","event":"started","test_count":3}
{"type":"test","event":"started","name":"my-crate::lib$real_test"}
{"type":"test","event":"ok","name":"my-crate::lib$real_test","exec_time":0.001}
{"type":"test","event":"started","name":"my-crate::lib$slow_test"}
{"type":"test","event":"ignored","name":"my-crate::lib$slow_test"}
{"type":"test","event":"started","name":"my-crate::lib$another"}
{"type":"test","event":"ok","name":"my-crate::lib$another","exec_time":0.001}
{"type":"suite","event":"ok","passed":2,"failed":0,"ignored":1,"measured":0,"filtered_out":0,"exec_time":0.002}
"#;
    let results = parse_nextest_output(output);
    assert_eq!(results.len(), 3);
    assert_eq!(
        results[1],
        TestResult {
            name: "my-crate::lib$slow_test".into(),
            outcome: TestOutcome::Ignored
        }
    );
}

#[test]
fn non_json_lines_are_skipped() {
    // nextest may mix human-readable output with JSON on stdout
    let output = r#"some random non-json line
{"type":"suite","event":"started","test_count":1}
another non-json line
{"type":"test","event":"started","name":"my-crate::lib$basic"}
{"type":"test","event":"ok","name":"my-crate::lib$basic","exec_time":0.001}
{"type":"suite","event":"ok","passed":1,"failed":0,"ignored":0,"measured":0,"filtered_out":0,"exec_time":0.001}
"#;
    let results = parse_nextest_output(output);
    assert_eq!(results.len(), 1);
    assert_eq!(results[0].name, "my-crate::lib$basic");
}

#[test]
fn multiple_suites_combined() {
    // nextest reports one suite per test binary
    let output = r#"{"type":"suite","event":"started","test_count":1}
{"type":"test","event":"started","name":"my-crate::unit_tests$unit_test"}
{"type":"test","event":"ok","name":"my-crate::unit_tests$unit_test","exec_time":0.001}
{"type":"suite","event":"ok","passed":1,"failed":0,"ignored":0,"measured":0,"filtered_out":0,"exec_time":0.001}
{"type":"suite","event":"started","test_count":2}
{"type":"test","event":"started","name":"my-crate::integration$test_a"}
{"type":"test","event":"ok","name":"my-crate::integration$test_a","exec_time":0.001}
{"type":"test","event":"started","name":"my-crate::integration$test_b"}
{"type":"test","event":"failed","name":"my-crate::integration$test_b","exec_time":0.002,"stdout":"boom"}
{"type":"suite","event":"failed","passed":1,"failed":1,"ignored":0,"measured":0,"filtered_out":0,"exec_time":0.003}
"#;
    let results = parse_nextest_output(output);
    assert_eq!(results.len(), 3);
    assert_eq!(results[0].name, "my-crate::unit_tests$unit_test");
    assert_eq!(results[1].name, "my-crate::integration$test_a");
    assert_eq!(
        results[2],
        TestResult {
            name: "my-crate::integration$test_b".into(),
            outcome: TestOutcome::Failed
        }
    );
}

#[test]
fn a_retried_test_is_reported_under_its_own_name() {
    let output = r#"{"type":"suite","event":"started","test_count":3}
{"type":"test","event":"started","name":"my-crate::lib$flaky"}
{"type":"test","event":"started","name":"my-crate::lib$red"}
{"type":"test","event":"started","name":"my-crate::lib$case#2"}
{"type":"test","event":"ok","name":"my-crate::lib$flaky#2","exec_time":0.001}
{"type":"test","event":"failed","name":"my-crate::lib$red#3","exec_time":0.001}
{"type":"test","event":"ok","name":"my-crate::lib$case#2","exec_time":0.001}
"#;
    let results = parse_nextest_output(output);

    let names: Vec<&str> = results.iter().map(|result| result.name.as_str()).collect();
    assert_eq!(
        names,
        [
            "my-crate::lib$flaky",
            "my-crate::lib$red",
            "my-crate::lib$case#2"
        ],
        "Nextest appends the attempt number to a retried test, which must not make it another test"
    );
}

#[test]
fn tests_that_nextest_reports_under_one_name_are_refused() {
    let mut executor = FakeExecutor {
        output: Some(CommandOutput {
            success: false,
            code: Some(100),
            status: "exit status: 100".into(),
            stdout: r#"{"type":"test","event":"failed","name":"foo::foo$works"}
{"type":"test","event":"ok","name":"foo::foo$works"}
{"type":"test","event":"ok","name":"foo::foo$other"}
"#
            .into(),
            stderr: String::new(),
        }),
    };

    let error = run_nextest_with_executor(Path::new("."), &mut executor)
        .expect_err("a library's failing test must not hide behind its binary's passing one")
        .to_string();

    assert!(
        error.contains("foo::foo$works") && !error.contains("foo::foo$other"),
        "the error should name exactly the ambiguous test: {error}"
    );
}

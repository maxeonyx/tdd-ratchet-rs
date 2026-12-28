# tdd-ratchet

TDD ratchet for pure Rust projects — enforces failing-first test workflow via git history.

## What it does

A dev dependency binary that wraps `cargo test` / `cargo nextest`. It reads ratchet input from the committed `.test-status.json` ledger, writes a local preview, and enforces that new tests must fail before they can pass by inspecting git history. On pull requests, the trusted ledger workflow validates the change and records the preview with a dedicated bot commit.

See [VISION.md](VISION.md) for full requirements and [PLAN.md](PLAN.md) for stories and design decisions.

## Install

```
curl -Lo ~/.local/bin/cargo-ratchet https://tdd-ratchet.maxeonyx.com/releases/cargo-ratchet-x86_64-linux
chmod +x ~/.local/bin/cargo-ratchet
```

This installs the latest release of the `cargo-ratchet` binary, enabling `cargo ratchet` as a subcommand. It runs the tests with `cargo nextest`, which must be installed too.

Alternative (build from source):

```
cargo install --git https://github.com/maxeonyx/tdd-ratchet-rs --locked
```

The `tdd-ratchet` crate on crates.io is an unmaintained 0.1.0; `cargo install tdd-ratchet` installs that, not the current release.

## Usage

```
cargo ratchet
cargo ratchet --help
cargo ratchet --version
```

Every observed failure remains a failure. External checks that a safe test runner cannot observe belong in a separate attestation system; the ratchet has no result-preservation exception.

Use `cargo ratchet --init` once, before enabling the trusted ledger workflow, to create the repository's adoption snapshot. After adoption, treat `.test-status.json` as bot-written output: commit test and implementation changes separately, push each state to a pull request, and wait for the trusted ledger workflow to record `pending` before implementing and `passing` afterward. A run leaves its preview in `.test-status.json`, so take the bot's commit with `git restore .test-status.json && git pull`.

Declare a deliberate rename or removal in `.tdd-ratchet.json`, with names as the ledger spells them:

```json
{"renames": {"<new name>": "<old name>"}, "removals": ["<name>"]}
```

The ratchet validates that instruction, records any rename bridge in the ledger, and keeps removals out of the ledger schema. Remove the instruction file after the bot records the transition.

The writer runs for same-repository pull requests. For a fork contribution, a maintainer must first move the commits onto a repository branch so the trusted workflow can validate and record the ledger without granting the fork a write path.

Do not run `cargo test` directly. The ratchet will ask you to add a "gatekeeper" test to enforce this.

## Developing

```
cargo ratchet
```

Prerequisites: Rust toolchain.

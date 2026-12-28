---
name: tdd-ratchet
description: When working in a Rust project that uses strict TDD enforcement
---

# tdd-ratchet

Use `tdd-ratchet` to enforce the rule that new tests must fail first before they can later pass.

## Install

Put the latest release of `cargo-ratchet` on your `PATH`. It needs `cargo nextest`.

```bash
curl -Lo ~/.cargo/bin/cargo-ratchet https://tdd-ratchet.maxeonyx.com/releases/cargo-ratchet-x86_64-linux
chmod +x ~/.cargo/bin/cargo-ratchet
```

## Usage

```bash
cargo ratchet         # Verify history and preview the next trusted ledger state
cargo ratchet --init  # One-time adoption snapshot, before enabling the trusted workflow
```

After adoption, do not commit `.test-status.json` by hand. Push each red or green code commit to a pull request and let the trusted ledger workflow record the corresponding status, then take its commit with `git restore .test-status.json && git pull`. Put deliberate test renames or removals in `.tdd-ratchet.json`, with names as the ledger spells them, and delete it once the workflow has recorded them:

```json
{"renames": {"<new name>": "<old name>"}, "removals": ["<name>"]}
```

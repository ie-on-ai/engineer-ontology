# Contributing

Issues and pull requests are welcome for:

- Bug fixes or ergonomics improvements in `ea`, `onto`, `books`, or `frame`
- Additional public-dataset equipment cases with verifiable scripts and `publish.decision: "yes"`
- Clearer documentation or AI-harness recipes (Claude Code, Codex, Antigravity)

## Quality checks before opening a PR

```sh
cargo test
cargo run --bin ea -- check --root workbench
cargo run --bin onto -- check --root workbench
```

## AI-assistance disclosure

Parts of the Rust tooling, tests, documentation, and case summaries in this repository were drafted and refactored with AI coding harnesses under human review, specification, and independent test verification by the repository author. Contributors remain accountable for every line submitted and should keep commit messages concise and free of automated co-author trailers.

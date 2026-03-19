# gimi-cicd

A fast, correct CI/CD pipeline engine written in Rust.

**CLI-first. No UI. No AI. Just pipelines.**

## Features

- **Pipeline YAML parsing and validation** — Define pipelines in YAML, validate before execution
- **DAG-based stage orchestration** — Sequential and parallel stage execution via dependency graph
- **Step executors** — Shell commands and Docker container builds
- **Variable interpolation** — Pipeline variables, secrets, environment variables, built-in GIMI_* variables
- **Secrets handling** — Environment variables, file-based secrets
- **Environments** — Per-environment variable overrides, freeze windows, approval requirements
- **Approval gates** — CLI-based interactive approval with Slack notifications
- **Failure strategies** — Retry with backoff, abort, skip
- **Deployment strategies** — Blue-green, canary (incremental rollout), rolling
- **Execution history** — SQLite-backed run history with `gimi logs`
- **Pipeline templates** — Built-in templates for common CI/CD patterns
- **Single binary** — Cross-platform, zero dependencies at runtime

## Quick Start

```bash
# Initialize a new project
gimi init

# Validate your pipeline
gimi validate

# Run the pipeline
gimi run

# View the execution DAG
gimi graph

# Check execution history
gimi logs --last
```

## Pipeline YAML

```yaml
version: "1"
name: my-pipeline

variables:
  app_name: my-app

stages:
  - name: build
    steps:
      - name: compile
        type: shell
        run: cargo build --release
        timeout: 10m

  - name: test
    depends_on: [build]
    steps:
      - name: unit-tests
        type: shell
        run: cargo test

  - name: lint
    parallel_with: test
    steps:
      - name: clippy
        type: shell
        run: cargo clippy -- -D warnings
```

## CLI Commands

| Command | Description |
|---------|-------------|
| `gimi init` | Scaffold a new project |
| `gimi validate` | Validate pipeline YAML |
| `gimi run` | Execute the pipeline |
| `gimi run --dry-run` | Print execution plan |
| `gimi run --stage build` | Run specific stage + deps |
| `gimi run --env staging` | Override target environment |
| `gimi graph` | Print stage DAG |
| `gimi list` | List pipeline files |
| `gimi logs` | Show execution history |
| `gimi logs --last` | Show last run details |
| `gimi env list` | List environments |
| `gimi config set key val` | Set configuration |

## Building from Source

```bash
# Requires Rust 1.75+
cargo build --release

# The binary is at target/release/gimi (or gimi.exe on Windows)
```

## Building for Windows

```bash
# Native build on Windows
cargo build --release

# Cross-compile from Linux
rustup target add x86_64-pc-windows-msvc
cargo build --release --target x86_64-pc-windows-msvc
```

## Architecture

```
gimi-cicd/
├── crates/
│   ├── gimi-cli/      # Binary — the `gimi` command
│   ├── gimi-core/     # Shared types, config, errors
│   ├── gimi-engine/   # Pipeline execution engine
│   └── gimi-notify/   # Notification dispatch
├── templates/         # Built-in pipeline templates
└── schemas/           # JSON Schema for pipeline YAML
```

## License

Apache 2.0

# Changelog

All notable changes to this project will be documented in this file.

## [0.3.0] - 2026-11-29

### Breaking Changes

- *(deps)* [**breaking**] Refresh Rust dependencies and replace chrono

### Features

- Add recoverable builds and harden remote host management
## [0.2.1] - 2026-11-07

### Bug Fixes

- *(release)* Support resuming existing tags
## [0.2.0] - 2026-11-06

### Features

- *(build)* [**breaking**] Improve remote builds and diagnostics

### Testing

- *(ssh)* Serialize loopback integration cases
## [0.1.0] - 2026-10-25

### Bug Fixes

- Resolve clippy warnings and formatting issues
- *(ssh)* Install key via raw user@hostname and drop redundant buildx create

### CI / Build

- Upgrade Rust toolchain and dependencies
- *(release)* Add cargo-dist release workflow

### Chores

- Add make check target to validate format, lint, and tests
- Use rust 1.99.0

### Features

- Add initial code
- Modernize tooling and implement parallel fleet management
- *(ssh)* Implement push_binary function for remote binary transfer
- Add Makefile and refactor HostProfile::new to use CreateHostOptions struct
- *(build)* Add remote project builds
- *(mcp)* Add safe agent integration

### Refactor

- Replace let _/expect with propagated errors and add nextest tooling

### Styling

- Apply cargo fmt across the project

### Testing

- Add integration test suite, lib.rs crate root, and improve dev setup

# Changelog

All notable changes to this project will be documented in this file. One changelog covers every crate, which share one version; an entry names its crate when it is not obvious (`sqlite:`, `cli:`).

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- `kiseri-macros` (procedural macros, re-exported by `kiseri`) and `kiseri-libsql` (remote Turso Cloud driver). Names reserved, no API yet.

## [0.0.0] - 2026-12-11

Reserves the crate names on crates.io and the `kiseri` formula in the Homebrew tap. No API yet.

### Added

- The workspace: `kiseri`, `kiseri-sqlite`, `kiseri-turso`, `kiseri-postgres`, and `kiseri-cli`, which builds the `kiseri` binary. No API yet.

[Unreleased]: https://github.com/riipandi/kiseri/compare/v0.0.0...HEAD
[0.0.0]: https://github.com/riipandi/kiseri/releases/tag/v0.0.0

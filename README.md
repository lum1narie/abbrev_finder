# abbrev_finder

A small Rust CLI prototype to compute minimal unique abbreviations for a list of words.

## Overview

`abbrev_finder` finds the shortest subsequence (not necessarily contiguous)
of characters for each input word such that the subsequence uniquely identifies
that word among the inputs. If no unique subsequence exists for a word,
the result for that word is an empty string.

This repository contains an initial implementation and unit tests under
`src/finder/` that describe the expected behaviour.
The primary entry point is `src/main.rs`.

## Quickstart (recommended)

The primary, distribution-independent way to build and run the CLI is via Cargo:

- Build and run:
  ```shell
  cargo run -- <words...>
  ```

  Example:
  ```shell
  cargo run -- fire earth wind water
  ```

- Run tests:
  ```shell
  cargo test
  ```

- Format (Rust):
  ```shell
  cargo fmt
  ```

Optional developer tooling (Nix / just)
- A Nix flake and a justfile are included
  for an ergonomic developer shell and wrapped commands.
- To use the Nix development shell (optional):
  ```shell
  nix develop
  ```
- Once in the dev shell you can use the included `just` helpers:
  ```shell
  just build
  just run fire earth wind water
  just fmt
  just lint
  ```

## Design notes

- The core algorithm is implemented in `src/finder/bfs.rs`
  using a breadth-first search (BFS) over candidate subsequences.
- Per-word lookup tables (position maps and per-position sorted character lists)
  are precomputed by the `indexes` helpers to enable efficient extension and matching.
- The crate is intended to be small and self-contained
  with no external runtime dependencies.

## Contributing

- Follow the existing style and conventions (80-column soft limit where practical).
- Add unit tests alongside implementation changes (tests live under `src/finder/`).
- Use the Cargo toolchain to build and test;
  the Nix dev shell / `just` helpers are optional conveniences.

## License

This project is licensed under the MIT License. See LICENSE for details.

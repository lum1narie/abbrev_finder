# AI Agent Context: abbrev_finder

## Project Overview

Rust CLI prototype that will compute minimal unique abbreviations for a list of words. `src/main.rs` is the entry point (currently a stub that prints `Hello Rust!`), and `src/finder.rs` hosts `AbbrevFinder` with lookup-table helpers and unit tests describing the expected behavior.

Note: CLI behavior and true implementation file locations
- CLI behavior: by default the program prints one line per input "word: abbrev".
  When run with `--raw` it prints a single space-separated line of abbreviations.
  Empty abbreviations are displayed as `_`.
- True implementation files: core finder implementation lives under `src/finder/`.

## Tech Stack

- **Language:** Rust
- **Dependency management:** Cargo
- **Environment management:** Nix Flakes (flake.nix + crane)
- **Helper tooling:** justfile, markdownlint-cli2, taplo, nixpkgs-fmt

1. Run `nix develop` from the project root to install the toolchain and helper utilities (just, markdownlint-cli2, taplo, nixpkgs-fmt).
2. Execute any build/test/format commands from within that shell (very thin shell, so re-run `nix develop` if you open a new terminal).

## Useful Commands

### Building & Running
- `nix build` (release build via Crane + nixpkgs)
- `nix run .#default` (runs the default binary)
- `just build`, `just build-release` (wrapped Cargo builds)
- `just run -- <args>` / `just run-release -- <args>` (pass-through to `cargo run`)

### Formatting & Linting
- `just fmt` (runs `cargo fmt`, `taplo format`, `nixpkgs-fmt .`, `markdownlint-cli2 --fix .`)
- `just lint` (runs `cargo clippy --all-targets --no-deps`)
- `just clippy-fix` (clippy with `--fix`/`--allow-staged`)
- `just check` (depends on `lint`, then `cargo fmt -- --check`, `nixpkgs-fmt --check .`, `markdownlint-cli2 --fix .`)
- `cargo fmt`, `cargo clippy`, `cargo test` can run directly inside `nix develop` for quick checks.

### Testing
- `cargo test` or `nix flake check` (flake check runs formatting, linting, doc, nextest, etc.).
- Tests live inside `src/finder.rs`; add new helper/unit tests when expanding finder logic.

## Project Structure

- `src/main.rs`: currently prints a placeholder string but will eventually parse CLI arguments and invoke `AbbrevFinder::find`.
- `src/finder.rs`: contains `AbbrevFinder` (pub(crate)) with `build_position_maps` (HashMap lookup tables per word) and a `find` stub; unit tests describe how abbreviations should behave.
- Tooling/config files: `justfile` (command aliases), `flake.nix` (Nix flake definitions with crane), `clippy.toml`, `.markdownlint-cli2.jsonc`, `.direnv/` (Nix-specific). There is no README yet, but updates affecting users should create/modify one.

## Style & Conventions

- Keep Rust/markdown text within ~80 characters when practical (instructions repeated in existing docs).
- Document functions with Arguments/Returns/Exceptions if exists and sections plus notes on unpredictable behavior.
- Prefer descriptive names like `AbbrevFinder`, `build_position_maps`; follow existing camel case and snake case conventions.
- Tests should live near the code under `#[cfg(test)]` unless a new crate-level suite justifies `tests/` (only add tests there when creating new public functionality).
- Comments/documentation must stay in English.

## Project-Specific Gotchas

- The crate currently warns about dead code (unused `AbbrevFinder` and helper functions); make sure new logic uses the API so rustc warnings disappear.
- Doc warnings are enabled (`-W missing-docs`), so keep crate/module-level documentation up to date.
- `just fmt` includes `taplo` and `markdownlint-cli2`; expect formatting steps that touch non-Rust files.
- When adding new dependencies, update both Cargo.toml and ensure they work in the Nix dev shell (update flake inputs if needed).

## AI Agent Rules from Memory

- Respond in the same language as the user prompt.
- Comments/docs must remain in English.
- If a change affects users, grow `README.md` and `AGENTS.md` accordingly.
- Prefer keeping `tests/` untouched unless expanding the API that requires new tests there.
- Avoid running `git` commands unless the user or the flake requires it.
- Commit instructions (gitflow/gitmoji) apply only when explicitly committing; you are not required to commit unless asked.

## Additional Context

- `justfile` is the primary shorthand for repeated Cargo/Nix commands, so check there before inventing new scripts.
- `flake.nix` uses Crane to manage `cargo` builds, Clippy/Docs/Nextest checks, and the dev shell; aligning with that output keeps CI consistent.
- Dev shell includes `just`, `markdownlint-cli2`, `nixpkgs-fmt`, `taplo`, so rely on those binaries rather than installing new ones globally.

## gitmojis

The meaning of row:

- `type`, `emoji`: as above
- `description`: The description of emoji.
- `kind`: The category of emoji.
- `utf8`: emoji in utf8 format.

| type | emoji | description | kind | utf8 |
| :------------- | :-------------------------- | :------------------------------------------------------------------- | :---------- | :--- |
| feat | :sparkles: | introduce new features | general | ✨ |
| breaking | :boom: | breaking: Introduce breaking changes | general | 💥 |
| validation | :safety_vest: | validation: Add or update code related to validation. | general | 🦺 |
| perf | :zap: | performance: improve performance | performance | ⚡️ |
| thread | :thread: | thread: Add or update code related to multithreading or concurrency. | performance | 🧵 |
| comment | :bulb: | comment: Add or update comments in source code. | codes | 💡 |
| refactor | :recycle: | recycle: refactor code | codes | ♻️ |
| fmt | :art: | format: improve structure / format of the code | codes | 🎨 |
| rm | :fire: | remove: remove code or files | codes | 🔥 |
| archit | :building_construction: | architecture: Make architectural changes. | codes | 🏗️ |
| types | :label: | types: Add or update types. | codes | 🏷️ |
| deprecate | :wastebasket: | deprecate: Deprecate code that needs to be cleaned up. | codes | 🗑️ |
| UI | :lipstick: | UI: add or update the UI and style files | looks | 💄 |
| txt | :speech_balloon: | text: Add or update text and literals. | looks | 💬 |
| locale | :globe_with_meridians: | locale: Internationalization and localization. | looks | 🌐 |
| a11y | :wheelchair: | a11y: Improve accessibility. | looks | ♿️ |
| UX | :children_crossing: | UX: Improve user experience / usability. | looks | 🚸 |
| hot-fix | :ambulance: | hot-fix: critical hotfix | fix | 🚑️ |
| small-fix | :adhesive_bandage: | small-fix: simple fix for a non-critical issue | fix | 🩹 |
| bug | :bug: | bug: fix a bug | fix | 🐛 |
| typo | :pencil2: | typo: Fix typos. | fix | ✏️ |
| warning-fix | :rotating_light: | warning-fix: fix compiler / linter warnings | fix | 🚨 |
| revert | :rewind: | revert: revert changes | fix | ⏪️ |
| secure | :lock: | secure: Fix security issues | fix | 🔒️ |
| DB | :card_file_box: | database: Perform database related changes. | resources | 🗃️ |
| rename | :truck: | rename: Move or rename resources (e.g.: files, paths, routes). | resources | 🚚 |
| secret | :closed_lock_with_key: | secret: add or update secrets | resources | 🔐 |
| assets | :bento: | assets: Add or update assets. | resources | 🍱 |
| seed | :seedling: | seed: Add or update seed files. | resources | 🌱 |
| doc | :memo: | doc: add or update documentation | document | 📝 |
| license | :page_facing_up: | license: Add or update license. | document | 📄 |
| log | :loud_sound: | add log: Add or update logs. | document | 🔊 |
| rm-log | :mute: | remove log: Remove logs. | document | 🔇 |
| test | :white_check_mark: | test: add, update, or pass tests | test | ✅ |
| analytics | :chart_with_upwards_trend: | analytics: Add or update analytics or track code. | tools | 📈 |
| CI | :green_heart: | CI: fix CI build | tools | 💚 |
| insp | :monocle_face: | inspect: Data exploration/inspection. | tools | 🧐 |
| init | :tada: | init: begin a project | status | 🎉 |
| WIP | :construction: | WIP: work in progress | status | 🚧 |
| deploy | :rocket: | deploy: deploy stuff | status | 🚀 |
| tag | :bookmark: | tag: release / version tags | status | 🔖 |
| merge | :twisted_rightwards_arrows: | merge: Merge branches. | status | 🔀 |
| pkg | :package: | package: Add or update compiled files or packages. | status | 📦️ |
| conf | :wrench: | conf: Add or update configuration files. | config | 🔧 |
| dev | :hammer: | dev: Add or update development scripts. | config | 🔨 |
| CI-conf | :construction_worker: | CI-conf: Add or update CI build system. | config | 👷 |
| depen | :heavy_plus_sign: | add dependency: Add a dependency. | dependency | ➕ |
| rm-depen | :heavy_minus_sign: | remove dependency: Remove a dependency. | dependency | ➖ |
| downgrade | :agrrow_down: | downgrade: Downgrade dependencies. | dependency | ⬇️ |
| upgrade | :arrow_up: | upgrade: Upgrade dependencies. | dependency | ⬆️ |
| pin | :pushpin: | pin: Pin dependencies to specific versions. | dependency | 📌 |
| ext-API | :alien: | external API: Update code due to external API changes. | dependency | 👽️ |
| contrib | :busts_in_silhouette: | contributor: Add or update contributor(s). | real world | 👥 |
| dev-exp | :technologist: | developer: Improve developer experience. | real world | 🧑‍💻 |
| money | :money_with_wings: | money: Add sponsorships or money related infrastructure. | real world | 💸 |
| bad | :poop: | bad: Write bad code that needs to be improved. | trash | 💩 |
| drunk | :beers: | drunk: Write code drunkenly. | trash | 🍻 |
| resp | :iphone: | responsive: Work on responsive design. | todo | 📱 |
| mock | :clown_face: | mock: Mock things. | todo | 🤡 |
| egg | :egg: | egg: Add or update an easter egg. | todo | 🥚 |
| ignore | :see_no_evil: | ignore: Add or update a .gitignore file. | todo | 🙈 |
| snap | :camera_flash: | snapshots: Add or update snapshots. | todo | 📸 |
| expt | :alembic: | experiments: Perform experiments. | todo | ⚗️ |
| SEO | :mag: | SEO: Improve SEO. | todo | 🔍️ |
| error | :goal_net: | errors: Catch errors. | todo | 🥅 |
| flag | :triangular_flag_on_post: | flag: Add, update, or remove feature flags. | todo | 🚩 |
| animation | :dizzy: | animation: Add or update animations and transitions. | todo | 💫 |
| roles | :passport_control: | roles: Work on code related to authorization, roles and permissions. | todo | 🛂 |
| rm-dead | :coffin: | remove dead: Remove dead code. | todo | ⚰️ |
| fail-test | :test_tube: | fail-test: Add a failing test. | todo | 🧪 |
| biz | :necktie: | business: Add or update business logic. | todo | 👔 |
| health | :stethoscope: | health: Add or update healthcheck. | todo | 🩺 |
| infrastructure | :bricks: | infrastructure: Infrastructure related changes. | todo | 🧱 |

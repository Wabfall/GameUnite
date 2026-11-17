# Contributing to GameUnite

Thanks for your interest in GameUnite! Bug reports, ideas, translations and pull requests are all welcome.

## Before you start

- Search the [issues](https://github.com/Wabfall/GameUnite/issues) to see whether your bug or idea is already being discussed.
- For anything larger than a small fix, open an issue first so we can agree on the approach before you spend time on it.
- GameUnite targets Windows 10/11 for now. Keep platform-specific code (registry, window focus, `%APPDATA%` paths…) behind the `platform` module of the crate concerned, so that macOS and Linux support stays possible.

## Development setup

You need Windows 10/11, [Rust stable](https://rustup.rs/) (MSVC toolchain with `rustfmt` and `clippy`, pinned by `rust-toolchain.toml`) and [Node.js 24](https://nodejs.org/).

```sh
npm ci && npm ci --prefix ui
npm run tauri dev
```

You don't need ES-DE or any games to work on GameUnite: `tests/fixtures/` and the end-to-end fixture (`e2e/fixture.ts`) provide test libraries with fake emulators.

## Checks

CI runs the following on every pull request. Please run them locally before pushing:

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace            # also regenerates ui/src/lib/bindings/
npm --prefix ui run check
npm --prefix ui test
```

If you changed a type shared with the UI, commit the regenerated files in `ui/src/lib/bindings/`: CI fails when they are out of date.

End-to-end tests drive the real executable and open windows on screen:

```sh
npm run e2e:build
npm run e2e
```

## Conventions

- **Language**: code, identifiers, comments, commit messages and documentation are in English. The UI ships in 14 languages (`ui/src/lib/i18n/languages.ts`): every new user-facing string gets a key in every `ui/src/lib/i18n/*.json` file, translated, with the same `{placeholders}` (`.claude/skills/gameunite-i18n/SKILL.md` explains how; a test checks that no key or placeholder is missing).
- **Commits**: [Conventional Commits](https://www.conventionalcommits.org/) with a scope, for example `feat(launcher): …`, `fix(ui): …`, `docs(design): …`, `test(e2e): …`.
- **Tests**: new behavior comes with tests. Domain logic belongs in the crates (`crates/gu-*`), which do not depend on Tauri and are easy to unit test.
- **ES-DE files**: GameUnite must never lose data in an ES-DE install. Writers preserve unknown fields and are tested with a read → write → read round trip.
- **Design changes**: significant decisions are recorded in [docs/design.md](docs/design.md).

## Pull requests

1. Fork the repository and create a branch from `main`.
2. Keep each pull request focused on one change.
3. Fill in the pull request template, including how you tested.
4. Make sure CI is green.

By contributing, you agree that your contributions are licensed under the GNU General Public License, version 3 or later, as described in the [README](README.md#license).

## Out of scope

GameUnite does not download, distribute or help obtain games, ROMs, BIOS files, firmware or decryption keys. Pull requests that add such features or link to such content will be closed.

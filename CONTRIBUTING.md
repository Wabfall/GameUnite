# Contributing to GameUnite

Thanks for your interest in GameUnite! It is a young project with one maintainer, so a first report from a device nobody has tried is worth as much as code.

## Ways to help

**Without writing code**

- **Try it and tell us where you got stuck.** Even "I gave up at the third screen" helps: open a [bug report](https://github.com/Wabfall/GameUnite/issues/new/choose).
- **Try it on a device nobody has tried**: a Steam Deck, an Android handheld (Retroid, AYN, Anbernic), a tablet, an Android TV box. The [device report](https://github.com/Wabfall/GameUnite/issues/new/choose) says what to look at.
- **Read a translation**: see [below](#translations).

**With code**

- The [good first issues](https://github.com/Wabfall/GameUnite/labels/good%20first%20issue) say which files to open and how to check the result.
- Flycast, melonDS, MAME, Vita3K and shadPS4 start with their own settings: GameUnite does not set them up yet. The existing presets (`crates/gu-quality/src/presets/`, `xemu.rs` is a short one) and controller adapters (`crates/gu-pads/src/adapters/`) are the models to follow.
- For anything larger than a small fix, open an issue first, so that we agree on the approach before you spend time on it. The [reference](docs/reference/README.md) says what each feature promises, what is out of scope and why; the [roadmap](ROADMAP.md) says what comes next.

## Development setup

You need [Rust](https://rustup.rs/) (the version is pinned by `rust-toolchain.toml`), [Node.js 24](https://nodejs.org/), and the usual tools of your system: the MSVC toolchain on Windows, Xcode's command line tools on macOS, [Tauri's packages](https://v2.tauri.app/start/prerequisites/#linux) on Linux.

```sh
git clone --recursive https://github.com/Wabfall/GameUnite && cd GameUnite
npm ci && npm ci --prefix ui
npm run tauri dev
```

For the interface alone, nothing to compile in Rust: `npm --prefix ui run check && npm --prefix ui test` takes less than a minute. The first Rust build takes a few minutes (two on a recent Mac).

You don't need ES-DE or any games to work on GameUnite: `tests/fixtures/` and the end-to-end fixture (`e2e/fixture.ts`) provide test libraries with fake emulators.

**On macOS**, give the Rust tests an empty home folder, or a test could write into your own emulators' settings:

```sh
RUSTUP_HOME="${RUSTUP_HOME:-$HOME/.rustup}" CARGO_HOME="${CARGO_HOME:-$HOME/.cargo}" HOME="$(mktemp -d)" cargo test --workspace
```

Keep code that depends on the system (registry, window focus, folders) in the `platform` module of its crate. Where to start in the documentation: [its front page](docs/README.md). How it works inside, and how to add an emulator, a console or a screen, is in the [technical documentation](docs/architecture.md); the rest in [building, testing and releasing](docs/building.md).

## Checks

CI runs the following on every pull request. Please run them locally before pushing:

```sh
npm run lint                      # ESLint, Prettier, reference check, typos, taplo, ruff, cargo-deny, cargo-machete
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace            # also regenerates ui/src/lib/bindings/ (on macOS, see above)
npm --prefix ui run check
npm --prefix ui test
```

`npm run lint` needs a few standalone tools besides Rust and Node:

```sh
cargo install --locked typos-cli taplo-cli cargo-deny cargo-machete   # or cargo binstall, or Scoop/Homebrew
pip install ruff                                                     # or uv tool install ruff
```

Most findings fix themselves: `npm --prefix ui run format` (Prettier), `npm --prefix ui run lint -- --fix` (ESLint), `taplo fmt`, `ruff format .`, `typos -w`. `npm ci` at the root also installs a [lefthook](https://lefthook.dev) pre-commit hook that runs these on the staged files. Optional extras: `cargo nextest run --workspace` (faster test runner; doctests still need `cargo test --doc`) and `cargo llvm-cov --workspace --html` (coverage report in `target/llvm-cov/html`).

Dependency policy (`deny.toml`): licences compatible with GPL-3.0-or-later, crates from crates.io only, no known vulnerability. To make `git blame` skip formatting-only commits: `git config blame.ignoreRevsFile .git-blame-ignore-revs`.

If you changed a type shared with the UI, commit the regenerated files in `ui/src/lib/bindings/`: CI fails when they are out of date.

End-to-end tests drive the real app on Windows, where they open windows on screen. On macOS and Linux they go through a bridge, without a window: [building](docs/building.md#testing) has the commands. You can also leave them to CI.

## Conventions

- **Language**: code, identifiers, comments, commit messages and documentation are in English. The UI ships in 14 languages (`ui/src/lib/i18n/languages.ts`): every new user-facing string gets a key in every `ui/src/lib/i18n/*.json` file, translated, with the same `{placeholders}` (`.claude/skills/gameunite-i18n/SKILL.md` explains how; a test checks that no key or placeholder is missing).
- **Commits**: [Conventional Commits](https://www.conventionalcommits.org/) with a scope, for example `feat(launcher): …`, `fix(ui): …`, `docs(design): …`, `test(e2e): …`.
- **Tests**: new behavior comes with tests. Domain logic belongs in the crates (`crates/gu-*`), which do not depend on Tauri and are easy to unit test.
- **ES-DE files**: GameUnite must never lose data in an ES-DE install. Writers preserve unknown fields and are tested with a read → write → read round trip.
- **Decisions**: a choice someone could question later is written down in the [decisions](docs/reference/decisions.md).

## Translations

English and French are kept by the maintainer. The other twelve languages were translated by AI agents and say "beta" in the app until someone who speaks the language has read the whole file.

1. Open `ui/src/lib/i18n/<language>.json` next to `en.json` (about 1,300 short texts).
2. Correct what sounds wrong. Keep the `{placeholders}` as they are, and keep button texts short: they are read from a couch.
3. Open a pull request. No setup is needed, GitHub's editor is enough, and part of a file is welcome. Once the whole file has been read, `beta: true` goes away in `ui/src/lib/i18n/languages.ts`.

You prefer not to touch files? The [translation report](https://github.com/Wabfall/GameUnite/issues/new/choose) takes a list of corrections.

## AI tools

GameUnite is built with AI agents and says so ([how it is made](README.md#how-gameunite-is-made)). You may use them too, on three conditions:

- **Say it** in the pull request, in one line: which tool, and for what.
- **Understand what you send.** You can explain every line and you ran the checks yourself.
- **Write to people yourself.** Issues, reviews and answers are written by you. A translator is fine if English is not your language.

The emulators GameUnite relies on have their own rules, and some refuse AI-written code or reports altogether. Read theirs before you report a problem there.

## Pull requests

1. Fork the repository and create a branch from `main`.
2. Keep each pull request focused on one change.
3. Fill in the pull request template, including how you tested.
4. Make sure CI is green. On a pull request from outside the project, it waits for the maintainer to start it.

By contributing, you agree that your contributions are licensed under the GNU General Public License, version 3 or later, as described in the [README](README.md#license).

## Out of scope

GameUnite does not download, distribute or help obtain games, ROMs, BIOS files, firmware or decryption keys. Pull requests that add such features or link to such content will be closed.

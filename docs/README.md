# Documentation

Start with the line that says what you came for. Each page stands alone; nothing else has to be read first.

| You want to | Read | Time |
|---|---|---|
| Use GameUnite: command line, scripts, collections, settings | [Using GameUnite](usage.md) | 10 min |
| Send a first change | [Contributing](../CONTRIBUTING.md) | 10 min |
| Understand the code | [Technical documentation](architecture.md) | 20 min |
| Know if something is a bug, or was decided | [Reference](reference/README.md), then the feature's sheet | 5 min |
| Add an emulator, a console, a command, a screen | [How to…](architecture.md#how-to) | 5 min |
| Make a theme | [Themes](themes.md) | 15 min |
| Build, test, release | [Building](building.md) | 15 min |
| Make it faster, or check that it still is | [Performance](performance.md) | 10 min |
| Try it on a device | [Manual checks](manual-tests/), one page per subject | — |

## In five minutes

1. GameUnite is a Rust core (`crates/`, one subject each), a window (`src-tauri/`) and an interface in Svelte (`ui/`). The interface decides nothing: it shows what the core sends.
2. A game goes through four steps: the import finds it (`gu-app/pipeline.rs`), `resolve.rs` finds what starts it, `prepare.rs` sets the emulator up, `play.rs` follows it to the end.
3. What GameUnite promises is in the [feature sheets](reference/features/), each promise with the test that checks it. A change of behaviour changes its sheet.
4. Why it is so is in the [decisions](reference/decisions.md): search there before proposing the opposite.
5. `cargo test --workspace` and `npm --prefix ui test` tell in a few minutes whether something broke.

## The rest

- [Original design](design.md) (version 1, Windows): the reasons behind the first choices. The code wins when they differ.
- [Theme ideas](themes-idees.md): a notebook, nothing decided.
- [Archive](archive/README.md): the plans of November 2026, 64,000 lines. History only.

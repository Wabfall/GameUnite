## What and why

<!-- What does this change, and why? Link the issue it fixes, e.g. "Fixes #123". -->

## How it was tested

<!-- Unit tests, e2e tests, manual checks (controller, keyboard, streaming, screen size…). -->

## AI tools

<!-- None, or which tool and for what ("Copilot for the tests"). See CONTRIBUTING.md, "AI tools". -->

## Checklist

- [ ] `cargo fmt`, `cargo clippy -D warnings` and `cargo test --workspace` pass
- [ ] `npm --prefix ui run check` and `npm --prefix ui test` pass
- [ ] Regenerated bindings in `ui/src/lib/bindings/` are committed (if shared types changed)
- [ ] New UI strings are in every language file
- [ ] Reference updated ([`docs/reference/`](../docs/reference/README.md)): a new screen in the gallery, a new behaviour in its feature sheet, a choice or a reversal in the decisions
- [ ] The screens listed in the `gallery` job's summary changed on purpose

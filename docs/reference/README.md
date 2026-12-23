# Reference

What GameUnite shows, what it promises, and why it is so. The page made from it (`npm run reference`) puts everything in one place, in French or English.

| Question | Where |
|---|---|
| What does this screen look like on a phone, a handheld, a TV? | the gallery, taken from the app itself (`npm run gallery`) |
| Is this a bug? | the feature's sheet, in [`features/`](features/) |
| Why is it like this? Did we not decide the opposite? | [`decisions.md`](decisions.md) |
| Is this device supported? | [`devices.md`](devices.md) |
| What will the next screen look like? | a mockup, before the code ([D44](decisions.md)) |

## Bug or not

- A promise that does not hold is a **bug**.
- What a sheet puts **out of scope** is not one: the answer is the sheet.
- The sheet says nothing: **decide**, then write it there, as a promise or as out of scope.

## With each change

| The change | What goes with it |
|---|---|
| A new view, setup screen or dialog | an entry in [`e2e/gallery/screens.ts`](../../e2e/gallery/screens.ts), and its id in a sheet |
| A new or different behaviour | the promise in the sheet, with its test |
| A choice someone could question later, or a reversal | a decision |
| Any screen that looks different | a look at the pictures that changed (the `gallery` job's summary, `gallery-changes` in its files) |

`npm run reference:check` (in CI's `lint` job) refuses a view without a picture, a promise whose test does not exist, a decision reversed on one side only, a text missing in one of the two languages. It cannot tell whether a promise is well worded or its test good enough: that is for the review.

## Writing a sheet

One file per feature, short: a sheet nobody reads protects nothing. English first, French on the line below, so that neither goes stale alone.

```markdown
# Remote play · Jouer à distance

One sentence.

FR: Une phrase.

## Promises

- **P1** What the player can count on, not how it is made.
  FR: La même chose en français.
  Test: `path/of/the.spec.ts › title of the test`; `crates/x/src/y.rs › name_of_the_test`
  By hand: `docs/manual-tests/x.md`
  Decisions: D31

## Out of scope

- **O1** What a player could expect and will not find.
  FR: …

## Depends on

`moonlight`, `sunshine`

## Screens

`game.remote`, `settings.remote`
```

A promise has a `Test:`, a `By hand:`, or both. By hand only when no test can do it.

## Writing a decision

At the end of [`decisions.md`](decisions.md), with the next number. What was chosen, why, and what was turned down: the last part is what stops the same discussion a year later.

A decision is never edited to say something else, nor removed. To reverse one, add a new decision with `replaces D7` on its second line, add `replaced by D45` to the old one, and correct the sheets that rest on it (the check names them).

## The gallery

`npm run e2e:build:bridge`, then `npm run gallery` (macOS and Linux, about a minute, no window): the real interface and core, on made-up games, with fixed answers for what depends on the machine ([`answers.ts`](../../e2e/gallery/answers.ts)). A screen that throws or does not show what it should fails the run. `GALLERY_ONLY=phone,home` takes only some of them, `GALLERY_LANG=de` shows another language.

`npm run gallery:compare -- <before> <after> <out>` compares two of them and draws what changed. In CI, a pull request is compared with `main`.

The pictures are drawn by Chromium. The app uses the system's own web view: what only WebKit does (macOS, Linux) still needs a look in the real app.

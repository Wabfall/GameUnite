# Menus reorganisation: one home per setting

Date: 2026-11-14. Status: proposed, waiting for Wabfall's approval. Plan: `docs/superpowers/plans/2026-11-14-menus-reorganisation.md`.

## 1. Problem

An audit of the menus (quick menu, Settings, game page) on `main` at `778ce4b` found that the line between "settings of a game" and "settings of GameUnite" is not visible anywhere, and the owner gets lost:

1. **Settings is one flat list of 17 sections.** Interface, Home, Theme, Controls, Launching, Emulators, Quality, Achievements, Library, Stores, Remote play, Scraper, Screensaver, Modes, Events, Setup and About sit side by side, with no grouping. Theme (GameUnite) is next to Controls, which is next to Launching (games).
2. **The same setting lives in several places.**
   - Mode and code: in Interface, in Modes and parental controls and in the quick menu.
   - Exit combo: in Launching and in Controls.
   - Emulator: in Launching › Emulators per system, in the Emulators section, on the system page, on the game page and in the quick menu.
   - Kid-mode rows: Modes opens the same editor as Home.
   - Scraper: in its section, as "Scraper…" in the quick menu, and as "Get info" per game and per system.
   - Show hidden games: in Library and in the quick menu.
3. **A game's own settings are scattered.**
   - The game page shows the emulator and disc chips.
   - Quality, widescreen and 60 fps exist only in the quick menu, appended **after "Quit GameUnite"** (`quickmenu.ts:84`).
   - Their defaults are in Settings › Quality, and nothing links the two.
4. **The quick menu mixes four scopes with no separation.** On a game shown in a custom collection, it has about twenty entries, for:
   - the game (collections, emulator, edit, scrape, hide);
   - the list (filter, letter);
   - the collection (rename, move, group);
   - GameUnite itself (hidden games, scraper, settings, screensaver, mode, code, quit).
5. **Settings can only be reached through the quick menu.** There is no tab and no icon.
6. **"Controls" mixes two things.**
   - Glyphs, button remapping and keyboard drive GameUnite's own navigation (accept, back, favorite…).
   - The exit combo and Players concern games.
   - "GameUnite sets up controllers" is a third place, in each emulator's detail page.
7. **Some sections are empty shells.**
   - Emulators: two buttons that open other screens.
   - Quality: three information lines and two settings.
   - Home: one button and a reset.
8. **Lines are misfiled.**
   - Interface holds start with Windows, add to Steam and the Android home app.
   - Launching holds the ES-DE gamelist write-back.
   - Stores has no order: the "pause downloads while playing" toggle sits between two stores.
   - Remote play mixes the client and host roles in one long list. Its titles are fake info lines, and selecting a device line removes it, while the line does not say so.
9. **"Setup" is ambiguous.** It reruns the first-run assistant, while "install" means emulator installation everywhere else.
10. **Wrong text.** "Exclude from GameUnite…" says the game comes back through "Settings › Library › Excluded PC games", but that line is in **Stores** (`sections.ts:497`).

## 2. Rule

**Each setting has exactly one home.** Elsewhere there is at most a shortcut that opens that same home: the same dialog, not a copy of it.

- **A game's settings** live with the game.
  - The game page shows them as chips: emulator, disc, quality.
  - The quick menu on a game offers the same dialogs.
- **Defaults and everything about GameUnite** live in Settings.
- **The quick menu** is about what has the focus. Its entries are grouped under headings, and GameUnite's own entries always come last, in the same order.

## 3. Design

### 3.1 Quick menu

Entries are grouped. Every group except the first shows a heading line, which cannot be focused.

| Group | Heading (FR / EN) | Entries (Full mode) |
|---|---|---|
| top | none | Close the game (while playing), Surprise me |
| list | Cette liste / This list | Filter and sort…, Go to letter… |
| game | Ce jeu / This game | Add to a collection…, Remove from « X », Change emulator…, **Quality and image…** (new; not for PC games), Edit details…, Get info, Hide this game, Exclude from GameUnite… (PC games) |
| system | Cette console / This system | Get info: X |
| collection | Collections / Collections | Rename…, Delete…, Move up/down, Group…, Hide/Show the collection, Show/Hide hidden collections |
| app | GameUnite | Settings…, Screensaver, Mode…, Quit GameUnite |

Removed from the quick menu, because they have a home in Settings:
- "Scraper…": Settings › Scraper › Open the scraper screen.
- "Show/Hide hidden games": Settings › Folders and systems.
- "Choose/Change the code…": Settings › Modes and parental controls.

The quality, widescreen and 60 fps lines are no longer appended to the menu. They move into the "Quality and image…" dialog.

Kiosk and Kid modes keep exactly what they keep today: Surprise me, Filter, Letter, Screensaver, Mode… and Quit.

### 3.2 A game's quality dialog

"Quality and image…" opens from the quick menu or from a new **Quality** chip on the game page. The chip shows only in Full mode, only for games that are not PC games, and reads `Quality: Automatic`. The dialog is titled "Quality: <game>" and has three lines:
- **Quality**: Smoother / Automatic / Prettier. Automatic reads "Automatic (default)".
- **Widescreen**: shown when a patch exists. Three choices:
  - Default (On) or Default (Off), which follows Settings › Default quality › Widescreen when a patch exists;
  - On;
  - Off.

  Today this line only toggles between Off and default.
- **60 fps**: shown when a patch exists. On or Off, with the existing warning before turning it on.

After a change, the dialog opens again with the changed line focused, like the "Add to a collection" dialog.

### 3.3 Settings: five titled groups

The left column shows group headings that cannot be focused. LB and RB still move through the sections in order and skip the headings.

| Group | Sections (id: label FR / EN) | Content |
|---|---|---|
| **Jeux et émulation / Games and emulation** | `emulators`: Émulateurs / Emulators | Manage emulators, **Emulator per system** (moved from Launching), System files (BIOS) |
| | `quality`: Qualité par défaut / Default quality | unchanged |
| | `gamepads` (new): Manettes en jeu / In-game controllers | Players, exit combo, combo buttons (moved from Controls and Launching) |
| | `launch`: Lancement / Launching | Window, delays, emulators that exit by themselves, pause, minimise, return to front, play time. Write-back, exit combo and emulators per system are moved out |
| | `cheevos`: Succès / Achievements | unchanged |
| **Bibliothèque / Library** | `library`: Dossiers et consoles / Folders and systems | as today, plus ES-DE write-back (moved from Launching) |
| | `stores`: Jeux PC / PC games | reordered: each store with its account, then local tools, then display (owned, duplicates, excluded), then downloads |
| | `scraper`: Scraper / Scraper | unchanged |
| **Interface / Interface** | `interface`: Langue et sons / Language and sounds | language, previews, interface sounds. Mode, code and start-up items are moved out |
| | `theme`: Thème et affichage / Theme and display | unchanged |
| | `home`: Accueil / Home | unchanged |
| | `controls`: Navigation / Navigation | glyphs, Nintendo A/B, controller and keyboard mapping **of GameUnite**. Exit combo and Players are moved out |
| | `saver`: Écran de veille / Screensaver | unchanged |
| **Famille / Family** | `parental`: Modes et contrôle parental / Modes and parental controls | unchanged (now the only home of mode and code) |
| **Système / System** | `startup` (new): Démarrage / Startup | full screen, start with Windows, add to Steam, Android home app (moved from Interface) |
| | `remote`: Jouer sur un autre PC / Play on another PC | client half of today's Remote play |
| | `host` (new): Partager ce PC / Share this PC | host half of today's Remote play |
| | `events`: Événements (scripts) / Events (scripts) | unchanged |
| | `setup`: Assistant de démarrage / Setup assistant | renamed |
| | `about`: À propos / About | unchanged |

Settings opens on the first section (Emulators). The left column is denser (8 px vertical padding) so that 20 sections and 5 headings fit at 1080p.

Lines whose action removes something say so in their value: "Paired · Forget", "12/11/2026 · Remove".

### 3.4 Top bar

A settings icon (sliders, drawn for GameUnite) sits before the clock in Full mode only. It opens Settings, unless Settings is already the page shown.

### 3.5 Texts

These strings point to settings paths and change with the new structure:

| Key | New target |
|---|---|
| `menu.exclude_pc.confirm` | Settings › PC games › Excluded PC games |
| `empty.library` | Settings › Folders and systems |
| `setup.accounts.settings` | Settings › Achievements and Scraper (unchanged, still right) |

`update.available` points to Settings › About and stays as it is.

`docs/design.md` §11 is rewritten to describe the groups.

## 4. Out of scope

- No change to `settings.json` keys, Rust commands, bindings or saved data: only where lines are shown changes.
- The Emulators section keeps opening the emulator list as its own screen, instead of listing emulators inline.
- No "Manage" button on the game page: the Menu button, already shown in the hints, opens the quick menu with its "This game" group.

## 5. Risks

- **The theme screenshots change on purpose**: Settings, game page, and every page with the top bar. The four `salon-*.png` baselines are regenerated and attached to the PR for review; they must not be updated silently.
- **Moving "Show hidden games" out of the quick menu** adds a step for unhiding a game: Menu › Settings… › Folders and systems. This is accepted: hidden games are a rare, managed action.
- Third-party themes that style `.opt` or `.set-sec` get two new unstyled elements, `.opt-head` and `.set-group`. Both inherit the theme's text colors through `--fg-faint`.

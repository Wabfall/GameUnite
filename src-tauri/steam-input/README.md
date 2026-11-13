# Steam Input template for GameUnite

`gameunite.vdf` is **not** in the repository: it must be exported from a real Steam Deck,
so it matches what Steam actually writes for the Deck's controls. L3.2 Step 1 is listed for
Wabfall in the execution order (section 6).

To make it, in Gaming Mode:

1. Steam › GameUnite › controller settings › edit the layout by hand:
   - left touchpad: mouse disabled;
   - right touchpad: scroll wheel;
   - L4/R4: page left/right;
   - L5/R5: `Select + Start` (GameUnite's exit combo);
   - Steam + B unchanged.
2. Export it as a personal template.
3. Copy the exported file from
   `~/.local/share/Steam/steamapps/common/Steam Controller Configs/<account id>/config/<app id>/`
   here as `gameunite.vdf`.

`gu_app::steam_shortcut::install_template_in(steam_dir, template)` copies it to
`<steam>/controller_base/templates/gameunite.vdf`; the location is checked on the Deck in
the manual test. No template is shipped until it has been exported, so the repository never
contains a guessed layout.

# Kiosk and Kid modes · Modes kiosque et enfant

Hand over the controller without worrying.

FR: Prêter la manette sans s'inquiéter.

## Promises

- **P1** In Kiosk mode nothing can be edited, hidden or set.
  FR: En mode kiosque, rien ne peut être modifié, caché ou réglé.
  Test: `e2e/tests/manage.spec.ts › Kiosk: no more editing; leaving asks for the code`; `ui/src/lib/menu.test.ts › Kiosk and Kid modes keep only what changes nothing`
- **P2** In Kid mode only the games marked for children, or under the chosen age, exist: in lists, search, collections and suggestions.
  FR: En mode enfant, seuls existent les jeux marqués pour enfants, ou sous l'âge choisi : dans les listes, la recherche, les collections et les suggestions.
  Test: `e2e/tests/manage.spec.ts › Kid: kid-friendly games only`; `crates/gu-library/src/query.rs › kid_restriction_applies_everywhere`
- **P3** Leaving asks for a four-digit code, touched, typed or pressed on the controller; three mistakes lock it for 30 seconds.
  FR: Sortir demande un code de quatre chiffres, touchés, tapés ou pressés sur la manette ; trois erreurs le bloquent 30 secondes.
  Test: `crates/gu-app/src/modes.rs › three_wrong_codes_lock_for_30_seconds`; `e2e/tests/manage.spec.ts › three wrong codes lock the input`; `e2e/tests/phone.spec.ts › the code: the digits by touch are the buttons of the pad`
  Decisions: D52
- **P4** A game can be hidden, and shown again from the settings.
  FR: Un jeu peut être caché, puis montré à nouveau depuis les réglages.
  Test: `e2e/tests/manage.spec.ts › hide from the quick menu, then show hidden games`

## Out of scope

- **O1** Protecting the computer itself: quitting GameUnite stays possible.
  FR: Protéger l'ordinateur lui-même : quitter GameUnite reste possible.
- **O2** Limiting play time.
  FR: Limiter le temps de jeu.

## Screens

`settings.parental`, `dialog.code`

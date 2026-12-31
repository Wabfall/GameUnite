# Devices

How far GameUnite is supported on each kind of device, and what that rests on (decision [D41](decisions.md)).

- **guaranteed**: tried for real before each release. A promise of a [feature sheet](features/) that fails there blocks the release.
- **expected**: built and tested automatically at each change, not tried on a real device each time. A failure is a bug.
- **best effort**: never tried on this device. It may work; a report is welcome and says what to fix.
- **no**: not possible, or not planned.

The code never asks which device it runs on. It asks what the device can do: `Capabilities` (`crates/gu-device/src/capabilities.rs`) for the system, the space of the window for the layout (`ui/src/lib/screen.ts`), the processor for the programs (`crates/gu-core/src/arch.rs`). A new device therefore needs no code of its own.

| Device | Level | What it rests on | FR |
|---|---|---|---|
| Windows 10 and 11 PC · PC Windows 10 et 11 | guaranteed | Every automatic test, the end-to-end ones included, and the owner's PC. Intel or AMD, 64 bits. | Tous les tests automatiques, de bout en bout compris, et le PC du propriétaire. Intel ou AMD, 64 bits. |
| Mac with Apple Silicon · Mac Apple Silicon | guaranteed | Automatic tests except the end-to-end ones, which run on the owner's Mac before a release. macOS 13 or later. | Les tests automatiques sauf ceux de bout en bout, lancés sur le Mac du propriétaire avant une sortie. macOS 13 ou plus récent. |
| Android phone, Galaxy S24 class · Téléphone Android, type Galaxy S24 | guaranteed | The app is built and started on an emulator at each change, and tried on the owner's phone before a release. | L'app est construite et démarrée sur un émulateur à chaque changement, et essayée sur le téléphone du propriétaire avant une sortie. |
| Linux PC · PC Linux | expected | Automatic tests on Ubuntu and an AppImage built for each release. | Les tests automatiques sur Ubuntu et une AppImage construite à chaque sortie. |
| Mac with an Intel processor · Mac Intel | expected | The same app as Apple Silicon, built for both processors; not started on an Intel Mac. | La même app que sur Apple Silicon, construite pour les deux processeurs ; pas démarrée sur un Mac Intel. |
| Steam Deck · Steam Deck | best effort | Its Gaming Mode and its graphics chip are recognised by tests, its screen is in the gallery and an AppImage is built for each release; nobody has tried it on the device. | Son mode Jeu et sa puce graphique sont reconnus par des tests, son écran est dans la galerie et une AppImage est construite à chaque sortie ; personne ne l'a essayé sur l'appareil. |
| Android handheld · Console portable Android | best effort | The handheld layout is in the gallery; Retroid, AYN and Anbernic devices were never tried. | L'affichage console portable est dans la galerie ; les Retroid, AYN et Anbernic n'ont jamais été essayées. |
| Android tablet or foldable · Tablette ou pliable Android | best effort | The tablet layout is in the gallery; never tried on a device. | L'affichage tablette est dans la galerie ; jamais essayé sur un appareil. |
| Android TV box · Boîtier Android TV | best effort | The TV layout is the one of a PC; never tried on a box. | L'affichage télé est celui d'un PC ; jamais essayé sur un boîtier. |
| Windows on ARM · Windows sur ARM | best effort | The Intel version, translated by Windows. | La version Intel, traduite par Windows. |
| Android older than 7, or not ARM 64 bits · Android avant la version 7, ou autre qu'ARM 64 bits | no | No build. | Aucune version construite. |
| iPhone, iPad, Apple TV · iPhone, iPad, Apple TV | no | An app cannot open another app's games there (D17). | Une app ne peut pas y ouvrir les jeux d'une autre (D17). |

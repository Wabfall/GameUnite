# System files · Fichiers système (BIOS)

Which files a console needs, where they go, and whether the ones here are right.

FR: Quels fichiers une console demande, où ils vont, et si ceux qui sont là sont les bons.

## Promises

- **P1** Each file a console needs is listed as recognised, unknown or missing, with what it is for.
  FR: Chaque fichier demandé par une console est listé comme reconnu, inconnu ou absent, avec son rôle.
  Test: `crates/gu-install/src/bios.rs › checks_present_unknown_and_missing`
- **P2** Files found in a folder of the player are recognised by their content and put in place under the right name.
  FR: Les fichiers trouvés dans un dossier du joueur sont reconnus à leur contenu et rangés sous le bon nom.
  Test: `crates/gu-install/src/bios.rs › imports_recognised_files_by_md5_under_their_expected_name`
- **P3** A required file that is missing is announced on the game's page, not after the launch.
  FR: Un fichier indispensable qui manque est annoncé sur la fiche du jeu, pas après le lancement.
  Test: `ui/src/lib/preflight.test.ts › only a required, missing file of this console counts`
- **P4** The PlayStation 3 firmware the player has is installed in RPCS3.
  FR: Le firmware PlayStation 3 que possède le joueur est installé dans RPCS3.
  Test: `crates/gu-app/src/ps3_firmware.rs › installs_a_pup_found_in_the_bios_folder`

## Out of scope

- **O1** Downloading them, or saying where to get them.
  FR: Les télécharger, ou dire où les trouver.
  Decisions: D11
- **O2** Copying them into another app's folder on Android, or checking them there: the system forbids it. The list only says what each console needs.
  FR: Les copier dans le dossier d'une autre app sur Android, ou les y vérifier : le système l'interdit. La liste dit seulement ce que chaque console demande.

## Depends on

`emulators`, `rpcs3`

## Screens

`system-files`

# Manual checks: signed Android APK and updates (A3)

Automated checks already run: the release-update logic has seven Rust tests with `FakeHttp`
(newer/older release, arm64 asset picked among others, release without an APK, private or failing
API, download under its own name); the Android target compiles the update commands and the Kotlin
installer; the release workflow is written but GitHub Actions does not start jobs yet (billing),
so the signed build below has not run.

Until the repository is public, the GitHub API answers 404 without a token (checked on
2026-11-13): the in-app update check and Obtainium both need either a public repository or a token.

- [ ] **Release job signs the APK**: push a `v*` tag, wait for the `android-apk` job: the release
      gains `GameUnite-<version>-arm64.apk` and its `.sha256`, and the notes show the SHA-256.
      *(for Wabfall: tag and GitHub secrets below)*
- [ ] **The APK is signed with the release key**: `apksigner verify --print-certs
      GameUnite-<version>-arm64.apk` shows the certificate of the keystore stored in the password manager,
      not the Android debug key. *(for Wabfall: the keystore and its passwords)*
- [ ] **Obtainium**: on the handheld, add `https://github.com/Wabfall/GameUnite` as a source (with
      a GitHub token while the repository is private), let it find the `arm64` APK, install it,
      and check that it offers the next release without reinstalling by hand.
- [ ] **Update from inside GameUnite**: install an older release, publish a newer one, open
      Settings > About > "Check for an update", accept: the APK downloads, Android shows its own
      installer confirmation, and after the update the library, the settings, the Keystore entry
      and the home-app choice are still there. *(for Wabfall: two releases and the device)*
- [ ] **The first install asks for the permission**: on a fresh device, the update (or the first
      APK install) opens "Install unknown apps" for GameUnite; allowing it and checking again
      completes the install. *(for Wabfall)*
- [ ] **No update when up to date**: with the newest version installed, "Check for an update" says
      GameUnite is up to date. *(`for Wabfall` once a release exists)*
- [ ] **Old Android versions**: on an Android 7 device (no per-app install permission), the APK
      installs without the permission screen. *(for Wabfall, only if such a device is around)*

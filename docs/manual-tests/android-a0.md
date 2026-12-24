# Manual checks: Android app shell (A0)

Automated checks already run: the Keystore bridge has a Rust test with a fake plugin bridge
(`set/get/delete` and a round trip), the Kotlin pad mapper has its JVM unit test, the Android
target compiles (`cargo check --target aarch64-linux-android --workspace`) and the plugin's
Gradle unit tests pass. The Keystore itself has no JVM test (no Robolectric in the project): its
real encryption is checked on the device below.

- [ ] **The app opens**: install the debug APK, start GameUnite: the interface is in landscape,
      immersive, and the home screen shows the empty library. *(for Wabfall: needs the handheld,
      phone or TV box)*
- [ ] **Library**: copy a few ROM folders and their ES-DE `gamelists` into the app's folder
      (`/sdcard/Android/data/app.gameunite/files`, the folder the `filesDir` command returns),
      import again from Settings > Library, then browse systems, collections and a game page.
      *(for Wabfall: test files and the device)*
- [ ] **Pads**: navigate with the D-pad/stick, confirm with A, go back with B, hold a direction
      for repeat, open the quick menu and move the focus with a second pad if available.
      *(for Wabfall)*
- [ ] **Remote**: on the TV box, navigate with the direction keys, confirm with OK and go back
      with Back; the on-screen keyboard still accepts typing in a text field. *(for Wabfall)*
- [ ] **Touch**: scroll the home rows and lists, tap a game, close a page. *(for Wabfall)*
- [ ] **Android's bar** (D51): touch the screen: the navigation bar shows and the page stops above it
      (beside it sideways); one Back gesture goes back. Press a button of the pad: the bar leaves and
      the page takes the whole screen. The keyboard of a text field covers nothing. Change
      Android's font or navigation mode with GameUnite open: by touch, the bar is still there. *(for Wabfall)*
- [ ] **Home app on**: Settings > Interface > "Use GameUnite as home screen" > "Use GameUnite as
      home screen"; Android opens its home app screen, choose GameUnite there, press Home: it
      comes back to GameUnite. *(for Wabfall)*
- [ ] **Home app off**: the same menu > "Stop using it as the home screen"; in Android's home app
      screen choose the previous launcher, press Home: it goes to that launcher. *(for Wabfall)*
- [ ] **Keystore survives a restart**: sign in to ScreenScraper (or enter the Steam key) in
      Settings, close GameUnite completely, start it again: the account is still there and a
      scrape/Steam refresh works without asking again. Change or remove it once: it is gone after
      the next start. *(for Wabfall: this is the device check the Rust fake cannot cover)*
- [ ] **Lifecycle**: play a preview video on the home screen, press Home while it plays: the
      video and the sound stop; come back: the interface responds again and no preview restarts
      by itself. *(for Wabfall)*

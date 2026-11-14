# Manual checks: screen formats

Automated: `screen.test.ts`, `e2e/tests/formats.spec.ts`, `theme-look` snapshots unchanged.

On the S24 (adb over the VPN, see the ref-configs notes): install the APK, then
- [ ] Landscape: two rows of covers on the home, hero name about 24 pt, hints small.
- [ ] Turn the phone: bottom tab bar, Continue card, rows; turn back: same game focused.
- [ ] Settings › Interface › Orientation: Landscape locks, Portrait locks, Automatic follows the phone.
- [ ] Fold unfolded: `adb shell wm size 1812x2176` and `wm density 420`, restart GameUnite: salon upright, medium sideways. `wm size reset`, `wm density reset`.
- [ ] Tablet: `wm size 1600x2560`, `wm density 320`: salon both ways. Reset.
- [ ] A game launched in portrait still opens in its emulator's orientation.

## Build without Windows developer mode
`npm run tauri android build -- --apk --target aarch64` fails at the jniLibs symlink; copy
`target/aarch64-linux-android/release/libgameunite_lib.so` to `src-tauri/gen/android/app/src/main/jniLibs/arm64-v8a/`, then
`gradlew assembleUniversalRelease -PtargetList=aarch64 -ParchList=arm64 -PabiList=arm64-v8a -x rustBuildUniversalRelease -x rustBuildArm64Release`.

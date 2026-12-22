# Release

Ship from `main` after a `release/x.y.z` or `hotfix/x.y.z` PR is merged.

---

## Checklist

1. `git status` clean on `main`, tests green: `cargo test -p v2core` and `./scripts/check-docs.sh`.
2. `[Unreleased]` in `CHANGELOG.md` lists everything that is going out.
3. Branch `release/x.y.z` (or hotfix).
4. Run `./scripts/bump-version.sh x.y.z` (build increments automatically).
5. Move changelog:
   - Rename `[Unreleased]` → `[x.y.z] - YYYY-MM-DD`
   - Insert a new empty `[Unreleased]` with the usual headings you actually use
   - Update the compare links at the bottom (`vPREV...vTHIS`, `vTHIS...HEAD`)
6. `./scripts/check-version.sh` must pass.
7. Open the PR. Title: `chore(release): x.y.z`.
8. After merge:

```bash
git checkout main
git pull --ff-only origin main
git tag -a "vX.Y.Z" -m "V2Open X.Y.Z"
git push origin "vX.Y.Z"
```

9. **GitHub Actions** runs [`.github/workflows/release.yml`](../.github/workflows/release.yml) on that tag: tests, `./build-macos.sh` for **arm64** and **x86_64**, zips `V2Open-{version}-build{N}-macos-arm64.zip` and `V2Open-{version}-build{N}-macos-x86_64.zip`, and a GitHub Release with the matching `[x.y.z]` section from `CHANGELOG.md`. No manual upload unless the workflow failed and you are recovering by hand.
   The same run's **Windows and Linux** job calls [`desktop.yml`](../.github/workflows/desktop.yml) and attaches `V2Open-{version}-windows-{x64,arm64}-setup.exe` / `.msi` and `V2Open-{version}-linux-{x64,arm64}.AppImage` / `.AppImage.zsync` / `.deb` (the `.zsync` is AppImageUpdate's delta metadata, made by `desktop/scripts/name-bundles.sh`; the AppImage's embedded update information points at it with `gh-releases-zsync|<owner>|<repo>|latest|V2Open-*-linux-<arch>.AppImage.zsync`) (a failed desktop bundle does not hold back the Mac and Android files).
   The same run's **Android** job runs `mobile/android/build-release.sh` on an Ubuntu runner (so a shortage of macOS runners cannot hold back the Release) and attaches `V2Open-{version}-build{N}-android-arm64-v8a.apk`, `…-armeabi-v7a.apk`, `…-x86_64.apk` and `…-universal.apk` (skipped, with a warning, when the Android signing secrets are not set).
10. Smoke-test About → version plate matches `x.y.z (build)`, on the Mac and on an Android phone.

CI and Android skip the tier promotion PRs (`dev` → `stage`, `stage` → `production`): that code already ran on `dev`, and the push to `production` runs both again. A newer push to the same PR or branch cancels the older run.

After every push to `production`, CI uploads **`V2Open-macos-arm64`** and **`V2Open-macos-x86_64`** zip artifacts, and the [Android workflow](../.github/workflows/android.yml) uploads **`V2Open-android`** (the four APKs and the signing report), each kept 14 days. Run the Android workflow by hand (**Actions → Android → Run workflow**) to get APKs from any branch; only `production` builds use the release key.

The README download banner (`docs/screenshots/download-cta*.png`) shows the Mac and Android home screens; after you replace `docs/screenshots/home.png` or `android-home.png`, regenerate it with `python3 scripts/render-download-cta.py` (needs Pillow).

---

## Signing on CI

Without Apple secrets the zips are ad-hoc. Users may need **Right-click → Open** the first time. With the secrets in [signing.md](signing.md) and [apple-ci-secrets.md](apple-ci-secrets.md), the same workflow signs with Developer ID, notarizes, and staples before zipping. System VPN still needs those provisioning profiles; an ad-hoc Packet Tunnel is not a system VPN.

Before the first signed release, run [scripts/encode-apple-secrets.sh](../scripts/encode-apple-secrets.sh) and set repository secrets, then `./scripts/pre-release-check.sh` before tagging.

---

## Android signing on CI

Android only installs an update signed with the **same key** as the installed app, so make the key once and keep it safe (a password manager and an offline copy). Lose it and every user has to uninstall and reinstall.

```bash
keytool -genkeypair -v -keystore v2open-release.jks -alias v2open \
  -keyalg RSA -keysize 4096 -validity 10000 -dname "CN=V2Open"
base64 -i v2open-release.jks | pbcopy        # → ANDROID_KEYSTORE_BASE64
```

Repository secrets (Settings → Secrets and variables → Actions):

| Secret | Value |
| --- | --- |
| `ANDROID_KEYSTORE_BASE64` | the `.jks` file, base64 |
| `ANDROID_KEYSTORE_PASSWORD` | keystore password |
| `ANDROID_KEY_ALIAS` | `v2open` (the `-alias` above) |
| `ANDROID_KEY_PASSWORD` | key password (same as the keystore password unless you set another) |

Without `ANDROID_KEYSTORE_BASE64` the release has no APKs and the workflow logs a warning. The release notes show the certificate's SHA-256, which must stay the same from one release to the next. Debug builds (`./gradlew assembleDebug`) use the local debug key, so a release APK cannot be installed over a debug one without uninstalling it first.

Release APKs are minified with R8 (`isMinifyEnabled = true`, rules in `mobile/android/app/proguard-rules.pro`; resources are not shrunk). Code called from native code by name must be kept there: the JNI class `app.v2open.core.V2Core` is, and `libbox.aar` brings its own rules for sing-box. Stack traces from a release build map back with `app/build/outputs/mapping/release/mapping.txt` of the same build. Before a release, install the release APK on the emulator and connect once: a missing keep rule shows up as a crash at launch or on connect, not in debug builds.

A local release build with the same key: set `V2OPEN_ANDROID_KEYSTORE` (path), `V2OPEN_ANDROID_KEYSTORE_PASSWORD`, `V2OPEN_ANDROID_KEY_ALIAS` and `V2OPEN_ANDROID_KEY_PASSWORD`, then run `mobile/android/build-release.sh`.

---

## What not to do

- Tag a commit that does not contain the version bump
- Reuse a tag or move it with `--force` after it was pushed
- Ship a MINOR without user-guide / locale updates for the new UI
- Bump MAJOR without a migration note in the changelog and [architecture.md](architecture.md)

---

## Version locations recap

See [versioning.md](versioning.md). The bump script is the only supported way to edit them in bulk.

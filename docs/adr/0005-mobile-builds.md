# ADR 0005: Mobile builds compile in CI from projects generated on each run

Date: 2026-12-17. Status: accepted.

## Context

Chesson targets Android and iOS (ADR 0001). Phase 0 only needs proof that the app compiles for both; nothing is
signed or released yet.

`tauri android init` and `tauri ios init` generate the native projects in `apps/desktop/gen/android` and
`apps/desktop/gen/apple`. Tauri's app template ignores only `gen/schemas`, so Tauri expects both projects to be
committed and edited for signing, permissions and store settings.

Generating them needs the Android SDK and NDK, or Xcode on macOS. Neither was available where this change was made,
and generated files are never written by hand.

## Decision

- **Generated in CI.** `.github/workflows/mobile.yml` runs `init` on every run. `apps/desktop/gen` stays git-ignored.
- **Android job.** Runs on `ubuntu-24.04` with Temurin JDK 17, the SDK from `android-actions/setup-android` and NDK
  27.3.13750724 (r27d) in `NDK_HOME`. Tauri 2 accepts NDK r19 or newer; r27d is the runner image's default NDK.
  `tauri android build --debug --apk --target aarch64` builds a debug APK, kept as a workflow artifact for 7 days.
  Gradle's downloaded modules and its distribution are cached between runs with `actions/cache`, keyed on the
  generated Gradle files, because Maven Central answers frequent requests from shared runner addresses with
  HTTP 429.
- **iOS job.** Runs on `macos-latest`. `tauri ios build --debug --no-sign --target aarch64-sim` builds for the Apple
  silicon simulator. The CLI's `--no-sign` passes `CODE_SIGNING_ALLOWED=NO` to `xcodebuild`, so no signing team is
  needed and the workflow does not call `xcodebuild` itself.
- **Whole workspace per device target.** The app does not depend on `chesson-store` or `chesson-engine` yet. Each
  job therefore runs Clippy on the workspace for `aarch64-linux-android` or `aarch64-apple-ios`. On Android the NDK's
  clang compiles the bundled SQLite.
- **Root `tauri` script.** The generated Gradle and Xcode projects call back into the CLI with `pnpm tauri ...` from
  `apps/desktop`. The root `package.json` forwards that script to `@chesson/ui`, where `@tauri-apps/cli` is installed.
- **No `RUSTFLAGS` for the APK build.** Tauri passes its Android link flags in `CARGO_TARGET_<triple>_RUSTFLAGS`.
  Cargo ignores those whenever `RUSTFLAGS` is set, so the APK step unsets it. The Clippy step still denies warnings.

## Consequences

- Each run spends a few minutes on `init`, Gradle and Xcode, and the iOS job uses macOS runner minutes.
- The generated projects change only when `@tauri-apps/cli` changes, because `pnpm-lock.yaml` pins it.
- Native customisation (signing, permissions, store metadata) needs the projects committed first. Before the first
  store build, generate them on a machine with the SDKs, commit them and narrow `.gitignore` to
  `apps/desktop/gen/schemas`. Tracked in [#7](https://github.com/Shumini/Chesson/issues/7).
- `crates/engine` compiles for iOS but spawns engines as child processes, which iOS forbids. Phase 3 links Stockfish
  as a library on mobile.

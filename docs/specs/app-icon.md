---
requirements: [FR-UI-11, NFR-LEG-02, NFR-FLEX-01]
---

# App icon

Every player sees the same icon in the Dock, the taskbar and on the phone: a close-up of the Chesson Regular white
knight on the brand green, without letters. It replaces the Phase 0 placeholder, which used the cburnett knight on
blue. The project owner chose the close-up over the whole piece on 22 December 2026. The work is
[#81](https://github.com/Shumini/Chesson/issues/81).

## Requirements covered

| ID | Acceptance criteria this slice meets | Test that proves it |
| --- | --- | --- |
| FR-UI-11 | On macOS a layered Icon Composer file with default, dark and tinted looks | `Bundle (macos-latest)` in CI, which fails when the built app has no `Assets.car` or names no icon |
| FR-UI-11 | The icons for Windows, Linux, Android and macOS 13 to 15 come from the same drawing | inspection of `design/app-icon/build.py` |
| FR-UI-11 | Mush approves the drawing | choice of 22 December 2026 |
| NFR-LEG-02 | The icon is our own art and listed with its licence | `THIRD_PARTY.md` |
| NFR-FLEX-01 | The Mac app asks for macOS 13.3 | the same CI step reads it from the built app |

## The files

`design/app-icon/build.py` takes the knight's shapes from the exported piece and writes everything else:

- **`Icon.icon`** for macOS 26 and later. Three flat layers (far ear, knight, shade) on a green gradient. macOS rounds
  the corners. The glass effects are off, because the art direction rules them out.
- **`icon.icns`** for macOS 13.3 to 15. The picture has its own round corners and the margin of Apple's older template.
- **PNG and ICO** for Windows and Linux. Round corners, no margin.
- **iOS** full squares, and **Android** layers with a one-colour version for themed icons. On Android the neck runs on
  below the visible part, because launchers move the layers. `tauri icon` writes these files, but a newly generated phone
  project starts with Tauri's own icon, so `mobile.yml` copies them in until the projects are committed
  ([#7](https://github.com/Shumini/Chesson/issues/7)).

## Edge cases

- **An old Xcode.** Tauri needs `actool` 26 or later for `Icon.icon`. With an older one it logs an error and builds the
  app without the layered icon. The CI step turns that into a failure.
- **A change to the knight.** The script stops if the exported piece no longer has the paths it expects.

## Out of scope

- The layered icon on iPhone and iPad: Tauri builds the iOS icon from PNG files, and the Xcode project is generated on
  each run until [#7](https://github.com/Shumini/Chesson/issues/7). Tracked in
  [#84](https://github.com/Shumini/Chesson/issues/84).
- Store pictures and a wordmark, which wait for the name ([#28](https://github.com/Shumini/Chesson/issues/28)).

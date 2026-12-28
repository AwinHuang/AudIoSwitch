# AudIoSwitch

**English** · [繁體中文](README.zh-TW.md) · [日本語](README.ja.md) · [Deutsch](README.de.md) · [Français](README.fr.md) · [Español](README.es.md)

**Alt+Tab for your Windows audio devices.**

Desktop speakers for work, a headset with a desk mic for meetings, and the headset mic for games? Save each pair of Windows default output and input devices as a profile. Switch like `Alt+Tab` — hold to preview, release to apply. For a movie, send sound to the TV and leave the microphone alone.

[**Download the portable Windows x64 ZIP**](https://github.com/AwinHuang/AudIoSwitch/releases/latest) · Under **Assets**, choose the file ending in `-windows-x64.zip`.

![Switcher with profiles for work, meetings, games and movies](docs/assets/readme/en/switcher-light.png)

Work is active. Release the shortcut to switch to Meeting, outlined in teal. The screenshots use simulated devices.

[Dark mode](docs/assets/readme/en/switcher-dark.png) · [Profiles](docs/assets/readme/en/profiles.png) · [Profile editor](docs/assets/readme/en/editor.png)

<details>
<summary>Watch the switch from Work to Gaming and back (GIF)</summary>

![The shortcut previews Meeting, moves to Gaming, then applies it. The second pass goes back to Work.](docs/assets/readme/en/switcher.gif)

</details>

[Install](#install) · [First switch](#first-switch) · [Shortcuts](#shortcuts) · [Personalization](#personalization) · [FAQ](#faq) · [Updates and backups](#updates-and-backups) · [Development and license](#development-and-license)

## Install

Tested on Windows 11 x64. Some hardware combinations still need testing. Extract the ZIP from [Releases](https://github.com/AwinHuang/AudIoSwitch/releases) to a writable folder and run `AudIoSwitch.exe`. Settings live next to the EXE by default. Compare the archive’s SHA-256 with the matching `.zip.sha256` file. **Source code (zip)** and **Code → Download ZIP** contain source files only.

**Change language** — Open **Settings → General → Display language**, choose a language or **Use system language**, then click **Save settings**. The change takes effect immediately. All six languages work offline.

### Build from source

Install Visual Studio Build Tools with **Desktop development with C++**, MSVC and Windows SDK, then install the Rust MSVC toolchain via [rustup](https://rustup.rs/). Clone or extract the source. In PowerShell, run `cargo build --release --locked` beside `Cargo.toml`. Copy `target\release\AudIoSwitch.exe` to a separate writable folder before running it so `cargo clean` leaves your settings intact.

## First switch

1. With your desk speakers and USB mic active, go to **Profiles → Create from current devices**. Name the profile **Work**, check both devices and click **Save**.
2. Click **Duplicate** beside Work and name the copy **Meeting**. Use **Choose device** for **Output** and **Input** to pick your headset and its mic. To keep whichever mic is active, select **Keep current** for Input.
3. Click **Save**. Saving alone never switches devices. Click **Preview** and press `Esc` to close Switcher without changing audio.
4. Click **Apply** beside Meeting. Check **Applied** and both devices. After the call, click **Apply** beside Work.

## Shortcuts

Shortcuts are off by default. Under **Settings → Quick switch**, click **Record**, press Ctrl, Alt or both with a letter or digit, then **Save settings**.

- Tap `Ctrl+Alt+J` to go forward or `Ctrl+Alt+Shift+J` to go back, assuming you recorded the first combination.
- Hold `Ctrl+Alt` and tap `J` to preview. Press `J` again or use the arrow keys. Release the modifiers or press `Enter` to apply. Press `Esc` before releasing to cancel.
- For a direct jump, use **Edit → Direct shortcut**, enter `Ctrl+Alt+2` and **Save**.
- Drag a profile’s left handle to reorder it. Click **Fixed order** to switch to **Most recent**. Click the tray icon to choose a profile or double-click to reopen the window.

## Personalization

Under **Edit → Profile icon**, pick a built-in icon or **Import image**, then **Save**. In **Devices**, changing a device image updates every profile using it immediately.

## FAQ

- **Still using the wrong mic?** AudIoSwitch changes only the standard Windows defaults. It leaves the default communications device and per-app overrides alone. Choose the system default in your meeting app. Some apps only pick up changes on the next call.
- **Offline or mismatched?** Available devices can still switch. Reconnect and click **Reapply**. Manual Windows changes are respected.
- **Close or quit?** By default, × hides the window and shortcuts stay active. Right-click the tray icon and select **Quit AudIoSwitch** to exit.
- **What happens at startup?** The last selection is applied once on normal startup. **Deselect** leaves current devices alone and clears that selection. For automatic launch, enable **Start at Windows sign-in** and click **Save settings**.

## Updates and backups

Quit and replace only the EXE. Keep `AudIoSwitch.toml`, images and other settings. Save changes before **Settings → Export ZIP**. The unencrypted archive includes names, device IDs and referenced images. Store it privately.

Use **Restore from ZIP** to review and replace settings, including language. The local folder and sign-in preference stay in place. On a new PC, use **Devices → Remap** for missing devices. Neither operation switches audio immediately. Verify the devices, then click **Apply** or **Reapply**.

## Development and license

Built with Rust, GPUI and Win32. Technical documentation in Traditional Chinese — [ARCHITECTURE](docs/ARCHITECTURE.md) · [AUDIO](docs/AUDIO.md) · [CONFIGURATION](docs/CONFIGURATION.md) · [UI-UX](docs/UI-UX.md) · [I18N](docs/I18N.md) · [TESTING](docs/TESTING.md) · [VALIDATION](docs/VALIDATION.md) · [RELEASING](docs/RELEASING.md) · [TODO](TODO.md)

Distributed under the [MIT License](LICENSE). [Tabler Icons v3.34.1](https://github.com/tabler/tabler-icons/tree/v3.34.1) have a [separate MIT license](assets/tabler/LICENSE). Include both licenses when redistributing.

# What Glisse supports

Glisse is a native Linux and Windows configurator for the [listed ATK Compx mice](mice.md), not a port of the entire ATK HUB suite. The reference for the mouse controls and runtime figures is ATK HUB 3.2.38. **Guide** shows one illustrated topic at a time in English, French or Spanish. In **Buttons → Guide**, select a label or a spot on the mouse to see its assignment. **Configure** opens the same editor as the settings page; selecting a spot never changes the mouse.

Click a setting’s name or chevron to see an illustrated explanation. The control on the right still changes the setting. Use the replay arrow to watch a diagram again, or turn off **Preferences → Animations** to see the final frame immediately.

## Mouse and receiver

The sidebar and button guide use an illustration of the detected model family. Glisse cannot reliably read the physical shell color. The swatches next to the mouse reflect the finishes listed for its hardware revision in ATK HUB and the ATK Store. For example, the [original X1](https://www.atk.store/products/atk-blazing-sky-x1-series-wireless-mouse) comes in black, white, metallic purple and metallic red, while the [X1 2.0](https://www.atk.store/products/atk-blazing-sky-x1-v2-series-esports-wireless-mouse) has different finishes by edition. Colors are approximate; special editions use their base color. Models with a single finish have no picker. Glisse remembers your choice locally by model ID, across wired and wireless connections. This does not change the LEDs or write to the mouse.

| Page | Controls, when supported |
| --- | --- |
| Sensitivity | Up to eight DPI stages, linked or independent axes, sensor-specific increments, polling rate and lift-off distance. |
| Performance | Sensor modes, Motion Sync, angle snapping, jitter filter, long range and angle calibration. Selected PAW3955 Master models also have a movable tracking center and a five-point sensitivity curve. 13K refers to sensor frames per second, not USB polling. |
| Buttons | Mouse actions, DPI, polling rate, profiles, shortcuts, media, bursts, macro playback, debounce and click testing. Some models add separate Fast Trigger delays, a two-button DPI shortcut, a scroll filter or quick turn. Primary click is protected. |
| Macros | Twelve editable slots, recording, step editing, delays and playback modes. Unknown data is protected, not erased. |
| Profiles | Four onboard slots on eligible firmware, local profiles and Glisse JSON import/export. Switching onboard profiles requires confirmation. Export saved profiles before any firmware operation. |
| Battery | Charge status, mouse and sensor sleep, low-battery desktop alerts and a tray icon. Where published, the 1 and 8 kHz figures are full-charge references, not remaining time. |
| Lighting | Per-stage colors, DPI effects and receiver lighting are separate capabilities. The A9 Pro Max stores stage colors but has no adjustable DPI LED. Its `373b:111b` receiver has no lighting control. Receiver settings are not included in profiles. |
| Updates | Independent firmware checks for the mouse and receiver, application updates, and guided 2.4 GHz pairing. Pairing can replace the existing association. Stopping the timer does not cancel a request already sent to the receiver. |
| Preferences | Theme, reduced motion, language, tray, startup and GNOME pointer settings where available. Desktop settings apply immediately to all mice. |

Glisse reads back device settings before writing and verifies changes afterward. A failed operation can leave some edits applied. Refresh before retrying. Hardware writes and pairing have **only been tested in simulation**.

## Firmware

**Check with ATK** requests the public catalog for the model's USB IDs and firmware family, not a serial number. A single receiver can report its own version even if the mouse is asleep. Connect the mouse by cable to update the mouse itself.

Glisse never flashes a raw `.bin` from the web. It offers installation only for a matching signed update available through Linux `fwupd` and LVFS. The device, version and connection are checked again before installation. On Windows, or if no signed update is available on Linux, use **ATK HUB** in a WebHID-compatible browser. Glisse pauses device traffic; close the browser tool before resuming.

ATK HUB is still needed for factory reset, recovery, combined mouse/receiver upgrades, receiver model correction and screen uploads. Glisse does not implement ATK accounts, cloud sharing, app-specific profile automation, Bluetooth, NearLink or other hardware protocols.

## Glisse updates

GitHub Actions embeds the repository's numeric ID in Linux and Windows x86-64 builds. A `vX.Y.Z` tag matching `Cargo.toml` creates a **draft** release. Publish it to make it visible to clients. Local builds without `GLISSE_REPOSITORY_ID` do not contact GitHub. To enable updates from the official repository when installing from source, run `GLISSE_REPOSITORY_ID=1516639914 ./installer.sh`.

Automatic checks can be disabled. Installation is always manual. Glisse checks the file size and GitHub's SHA-256 digest; these are not an independent publisher signature.

- **Linux:** user installations and eligible AppImages are replaced atomically. DEB and RPM packages open in the system installer. Other installations download a separate AppImage.
- **Windows:** Glisse saves the verified NSIS installer to a new folder in Downloads. Open the folder, quit Glisse from the tray, then run the installer yourself. The download location must support Windows’ Internet zone marker.

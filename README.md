# Glisse

**Configure your ATK mouse on Linux and Windows with one fast, lightweight app.**

Built in Rust, Glisse brings DPI settings, button mapping and battery status together in an elegant interface.

[<img src="docs/sensitivity.png" width="49%" alt="DPI stages and polling rate in dark mode">](docs/sensitivity.png)
[<img src="docs/buttons.png" width="49%" alt="Button assignments and debounce time in light mode">](docs/buttons.png)

## Supported mice

- **ATK Blazing Sky X1** — experimental [Linux support](docs/mice.md#blazing-sky-x1-holtek-linux) over USB and with the 8K Nano receiver.
- **ATK A9 Pro Max** — settings read over USB and 2.4 GHz on Linux hardware.
- [Supported A9, F1, X1, Z1, U2, Y9 and other models](docs/mice.md).

Windows device support is experimental. Writes are simulation-tested only. No Bluetooth support.

See [features and update limits](docs/features.md). Glisse checks ATK’s firmware catalog on both platforms. Firmware installation via fwupd is Linux-only.

## Install

Download the installer or package for your system from [GitHub Releases](https://github.com/nils010485/glisse/releases).

**Windows 10/11 x64** — run `Glisse-<version>-windows-x86_64-setup.exe` and open Glisse from Start. The [NSIS installer](packaging/README.md#windows-x64) includes GTK and uses the built-in Windows HID driver. No administrator access needed. Quit Glisse from the system tray before upgrading or uninstalling.

**Linux** — use a DEB, RPM or [AppImage](packaging/USB.md). To build from source, install Rust 1.92+, pkg-config and GTK 4.16+ development files, then run:

```sh
./acces-usb.sh
./installer.sh
```

## Updates

Release builds check GitHub for a new stable version once a day. Choose **Updates** to check manually or turn automatic checks off. Glisse verifies the download before you install it. See [how updates work on each platform](docs/features.md#glisse-updates).

## License

Glisse is licensed under the [GNU General Public License, version 3 or later](LICENSE) (GPL-3.0-or-later).

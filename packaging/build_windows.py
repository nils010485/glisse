#!/usr/bin/env python3
"""Bundle a previously built x86_64-pc-windows-gnu binary with its MSYS2 GTK runtime."""

import argparse
import hashlib
import os
import re
import shutil
import subprocess
import tempfile
from pathlib import Path

from build import APP_ID, HERE, ROOT, run, version

WINDOWS = HERE / "windows"
PIXBUF = Path("lib/gdk-pixbuf-2.0/2.10.0")
SYSTEM_DLLS = set("""
advapi32 bcrypt bcryptprimitives cfgmgr32 comctl32 comdlg32 crypt32 d3d11 d3d12 dcomp dnsapi
dwmapi dwrite dxgi gdi32 gdiplus hid imm32 iphlpapi kernel32 ktmw32 msvcrt msimg32 ncrypt ntdll
ole32 oleaut32 opengl32 propsys psapi rpcrt4 secur32 setupapi shcore shell32 shlwapi
ucrtbase user32 userenv usp10 uxtheme version winhttp winmm winspool ws2_32 wtsapi32
""".split())


def imports(path):
    info = subprocess.check_output(["objdump", "-p", path], text=True, errors="replace")
    if "pei-x86-64" not in info:
        raise SystemExit(f"Not a Windows x64 binary: {path}")
    return re.findall(r"DLL Name: (\S+)", info)


def runtime(prefix, app, binaries):
    libraries = {p.name.lower(): p for p in (prefix / "bin").glob("*.dll")}
    bundled = set()
    while binaries:
        for name in imports(binaries.pop()):
            name = name.lower()
            if name in bundled or name.startswith(("api-ms-win-", "ext-ms-win-")):
                continue
            if Path(name).stem in SYSTEM_DLLS:
                continue
            if name not in libraries:
                raise SystemExit(f"Unresolved Windows import: {name}")
            library = libraries[name]
            shutil.copyfile(library, app / "bin" / library.name)
            bundled.add(name)
            binaries.append(library)
    if "libgtk-4-1.dll" not in bundled:
        raise SystemExit("The executable is not linked against GTK 4")
    print(f"Bundled {len(bundled)} runtime DLLs")


def pixbuf_loaders(prefix, app):
    source = prefix / PIXBUF
    target = app / PIXBUF
    (target / "loaders").mkdir(parents=True)
    cache = source / "loaders.cache"
    if not cache.is_file():
        raise SystemExit("Run gdk-pixbuf-query-loaders --update-cache in UCRT64 first")
    blocks = []
    loaders = []
    for block in cache.read_text(encoding="utf-8").split("\n\n"):
        lines = [line for line in block.splitlines() if not line.startswith("#")]
        if len(lines) < 2 or lines[1].split()[0] not in ('"svg"', '"png"', '"ico"'):
            continue
        name = re.split(r"[/\\]", lines[0].strip('"'))[-1]
        if not re.fullmatch(r"[\w.-]+\.dll", name):
            raise SystemExit(f"Unexpected pixbuf module: {name}")
        path = PIXBUF / "loaders" / name
        shutil.copyfile(prefix / path, app / path)
        loaders.append(app / path)
        # GdkPixbuf resolves these paths against the runtime prefix, not the working directory.
        lines[0] = f'"{path.as_posix()}"'
        blocks.append("\n".join(lines))
    if not any('\n"svg" ' in block for block in blocks):
        raise SystemExit("Missing SVG loader; install librsvg and refresh the pixbuf cache")
    (target / "loaders.cache").write_text("\n\n".join(blocks) + "\n\n", encoding="utf-8", newline="\n")
    return loaders


def stage(binary, prefix, app):
    (app / "bin").mkdir(parents=True)
    shutil.copyfile(binary, app / "bin/glisse.exe")
    runtime(prefix, app, [binary, *pixbuf_loaders(prefix, app)])
    for directory in ("etc/fonts", "share/icons/hicolor", "share/icons/Adwaita", "share/glib-2.0/schemas"):
        shutil.copytree(prefix / directory, app / directory,
                        ignore=shutil.ignore_patterns("cursors", "icon-theme.cache", "gschemas.compiled"))
    icon = app / "share/icons/hicolor/scalable/apps" / f"{APP_ID}.svg"
    icon.parent.mkdir(exist_ok=True, parents=True)
    shutil.copyfile(ROOT / "assets/mark.svg", icon)
    run("glib-compile-schemas", "--strict", app / "share/glib-2.0/schemas")
    for lang in ("fr", "es"):
        directory = Path(f"share/locale/{lang}/LC_MESSAGES")
        (app / directory).mkdir(parents=True)
        for catalog in ("gtk40", "gdk-pixbuf", "glib20"):
            path = directory / f"{catalog}.mo"
            shutil.copyfile(prefix / path, app / path)
    shutil.copyfile(HERE / "copyright", app / "COPYRIGHT.txt")
    shutil.copyfile(ROOT / "LICENSE", app / "LICENSE.txt")
    for directory in (prefix / "share/licenses").iterdir():
        if directory.is_dir():
            shutil.copytree(directory, app / "share/licenses" / directory.name)


def installer(app, value, out):
    # Delete only installed files, never a user's entire installation directory.
    commands = []
    for path in sorted(app.rglob("*"), reverse=True):
        name = path.relative_to(app).as_posix().replace("/", "\\")
        if any(c in name for c in '$"\r\n'):
            raise SystemExit(f"Invalid NSIS filename: {name}")
        action = "RMDir" if path.is_dir() else "Delete"
        commands.append(f'{action} "$INSTDIR\\{name}"')
    (app.parent / "remove.nsh").write_text("\n".join(commands), encoding="utf-8-sig")
    filename = f"Glisse-{value}-windows-x86_64-setup.exe"
    flag = "/" if os.name == "nt" else "-"
    run(
        "makensis", f"{flag}V2", f"{flag}WX", f"{flag}INPUTCHARSET", "UTF8",
        f"{flag}DVERSION={value}", f"{flag}DWORK={app.parent}", f"{flag}DOUTPUT={filename}",
        WINDOWS / "installer.nsi",
    )
    artifact = app.parent / filename
    imports(artifact)
    out.mkdir(parents=True, exist_ok=True)
    shutil.copyfile(artifact, out / filename)
    with (out / filename).open("rb") as stream:
        digest = hashlib.file_digest(stream, "sha256").hexdigest()
    (out / "SHA256SUMS-windows").write_text(f"{digest}  {filename}\n", encoding="ascii", newline="\n")
    print(out / filename)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", type=Path, default=ROOT / "target/x86_64-pc-windows-gnu/release/glisse.exe")
    parser.add_argument("--prefix", type=Path, required=True, help="MSYS2 UCRT64 prefix")
    parser.add_argument("--out", type=Path, default=ROOT / "dist")
    parser.add_argument("--tag", help="Require this tag to match the package version")
    args = parser.parse_args()
    value = version(args.tag)
    os.environ["LC_ALL"] = "C"
    with tempfile.TemporaryDirectory(prefix="glisse-") as temp:
        app = Path(temp) / "app"
        stage(args.binary.resolve(strict=True), args.prefix.resolve(strict=True), app)
        installer(app, value, args.out)


if __name__ == "__main__":
    main()

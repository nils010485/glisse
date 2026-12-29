#!/usr/bin/env python3
import hashlib
import os
import re
import shutil
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
LIB = Path("/usr/lib/x86_64-linux-gnu")
SHARE = Path("/usr/share")
RUNTIME_URL = "https://github.com/AppImage/type2-runtime/releases/download/20251108/runtime-x86_64"
RUNTIME_SHA256 = "2fca8b443c92510f1483a883f60061ad09b46b978b2631c807cd873a47ec260d"
HOST_LIBS = {
    "libc.so.6", "libm.so.6", "libdl.so.2", "libpthread.so.0", "librt.so.1",
    "libresolv.so.2", "libgcc_s.so.1", "libstdc++.so.6",
}


def output(*command):
    return subprocess.check_output(command, text=True)


def runtime(work):
    if "APPIMAGE_RUNTIME" in os.environ:
        path = Path(os.environ["APPIMAGE_RUNTIME"])
    else:
        path = work / "runtime-x86_64"
        subprocess.run([
            "curl", "--fail", "--location", "--silent", "--show-error", "--retry", "3",
            "--proto", "=https", "--output", path, RUNTIME_URL,
        ], check=True)
    data = path.read_bytes()
    if hashlib.sha256(data).hexdigest() != RUNTIME_SHA256:
        raise SystemExit("Unexpected AppImage runtime SHA-256")
    return data


def libraries(usr):
    pixbuf = LIB / "gdk-pixbuf-2.0"
    modules = {
        pixbuf / "gdk-pixbuf-query-loaders": "bin/gdk-pixbuf-query-loaders",
        pixbuf / "2.10.0/loaders/libpixbufloader_svg.so": "lib/pixbuf/libpixbufloader-svg.so",
        LIB / "gio/modules/libdconfsettings.so": "lib/gio/modules/libdconfsettings.so",
    }
    if not all(path.exists() for path in modules):
        raise SystemExit("Build the AppImage in Debian 13 amd64 with librsvg2-common and dconf-gsettings-backend")
    files = modules.copy()
    for elf in [usr / "bin/glisse", *modules]:
        deps = output("ldd", "-r", elf)
        if "not found" in deps or "undefined symbol" in deps:
            raise SystemExit(deps)
        for soname, path in re.findall(r"(\S+) => (/\S+)", deps):
            if soname not in HOST_LIBS:
                files[Path(path)] = f"lib/{soname}"
    for src, dest in files.items():
        (usr / dest).parent.mkdir(exist_ok=True, parents=True)
        shutil.copy(src, usr / dest)
    owners = output("dpkg-query", "-S", *(path.resolve() for path in files))
    return {line.split(":")[0] for line in owners.splitlines()}


def resources(appdir, app_id):
    share = appdir / "usr/share"
    schemas = share / "glib-2.0/schemas"
    schemas.mkdir(parents=True)
    for xml in (SHARE / "glib-2.0/schemas").glob("org.gtk.gtk4.*.gschema.xml"):
        shutil.copy(xml, schemas)
    subprocess.run(["glib-compile-schemas", "--strict", schemas], check=True)
    for name in (
        "locale/es/LC_MESSAGES/gtk40.mo",
        "locale/fr/LC_MESSAGES/gtk40.mo",
        "icons/hicolor/index.theme",
        "mime/mime.cache",
    ):
        (share / name).parent.mkdir(parents=True, exist_ok=True)
        shutil.copy(SHARE / name, share / name)
    shutil.copytree(
        SHARE / "icons/Adwaita", share / "icons/Adwaita",
        ignore=shutil.ignore_patterns("cursors", "icon-theme.cache"),
    )
    shutil.copy(HERE / "AppRun", appdir)
    (appdir / f"{app_id}.desktop").symlink_to(f"usr/share/applications/{app_id}.desktop")
    icon = f"icons/hicolor/scalable/apps/{app_id}.svg"
    (appdir / f"{app_id}.svg").symlink_to(f"usr/share/{icon}")
    subprocess.run(["rsvg-convert", "-w", "256", "-o", appdir / ".DirIcon", share / icon], check=True)


def notices(usr, packages):
    packages.update({"libgtk-4-common", "adwaita-icon-theme", "hicolor-icon-theme", "shared-mime-info"})
    docs = usr / "share/doc"
    for package in sorted(packages):
        (docs / package).mkdir()
        shutil.copy(SHARE / "doc" / package / "copyright", docs / package)
    versions = output("dpkg-query", "-W", "-f=${Package}\t${Version}\n", *sorted(packages))
    (docs / "glisse/bundled-packages.tsv").write_text(versions)
    shutil.copytree(SHARE / "common-licenses", usr / "share/common-licenses")
    shutil.copy(HERE / "runtime.LICENSE", docs / "glisse")


def main():
    source, dest, app_id = sys.argv[1:]
    image = Path(dest)
    work = image.parent
    appdir = work / "AppDir"
    usr = appdir / "usr"
    shutil.copytree(source, usr)
    packages = libraries(usr)
    resources(appdir, app_id)
    notices(usr, packages)
    header = runtime(work)
    squash = work / "glisse.squashfs"
    subprocess.run([
        "mksquashfs", appdir, squash, "-noappend", "-all-root", "-comp", "zstd",
        "-no-progress", "-quiet",
    ], check=True)
    with image.open("wb") as stream, squash.open("rb") as payload:
        stream.write(header)
        shutil.copyfileobj(payload, stream)
    image.chmod(0o755)


if __name__ == "__main__":
    main()

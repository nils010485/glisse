#!/usr/bin/env python3
import argparse
import hashlib
import os
import re
import shutil
import subprocess
import tempfile
import tomllib
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent
APP_ID = "io.github.glisseapp.Glisse"
RULE = "70-atk-a9.rules"
FORMATS = ("deb", "rpm", "appimage")


def run(*command, **kwargs):
    subprocess.run(command, check=True, **kwargs)


def output(*command):
    return subprocess.check_output(command, text=True).strip()


def version(tag):
    package = tomllib.loads((ROOT / "Cargo.toml").read_text(encoding="utf-8"))["package"]
    value = package["version"]
    if package["name"] != "glisse" or not re.fullmatch(r"[0-9]+\.[0-9]+\.[0-9]+", value):
        raise SystemExit("Expected glisse and a stable X.Y.Z version in Cargo.toml")
    if tag is not None and tag != f"v{value}":
        raise SystemExit(f"Tag {tag!r} does not match v{value}")
    return value


def stage(binary, usr):
    files = {
        binary: "bin/glisse",
        ROOT / RULE: f"lib/udev/rules.d/{RULE}",
        ROOT / "assets/mark.svg": f"share/icons/hicolor/scalable/apps/{APP_ID}.svg",
        HERE / f"{APP_ID}.desktop": f"share/applications/{APP_ID}.desktop",
        HERE / f"{APP_ID}.metainfo.xml": f"share/metainfo/{APP_ID}.metainfo.xml",
        HERE / "copyright": "share/doc/glisse/copyright",
        ROOT / "LICENSE": "share/doc/glisse/LICENSE",
        HERE / "USB.md": "share/doc/glisse/USB.md",
    }
    for src, dest in files.items():
        run("install", "-Dm755" if src == binary else "-Dm644", src, usr / dest)
    exe = usr / "bin/glisse"
    with exe.open("rb") as stream:
        header = stream.read(20)
    if header[:6] != b"\x7fELF\x02\x01" or header[18:20] != b"\x3e\x00":
        raise SystemExit("Expected an x86_64 Linux ELF binary")
    if "[libgtk-4.so.1]" not in output("readelf", "-d", exe):
        raise SystemExit("Expected a GTK 4 executable")
    run("pkg-config", "--print-errors", "--atleast-version=4.16", "gtk4")
    run("desktop-file-validate", usr / f"share/applications/{APP_ID}.desktop")
    run("appstreamcli", "validate", "--no-net", usr / f"share/metainfo/{APP_ID}.metainfo.xml")
    run("udevadm", "verify", usr / f"lib/udev/rules.d/{RULE}")
    run(exe, "--help", stdout=subprocess.DEVNULL)


def deb(work, value):
    root = work / "SOURCES"
    info = output("readelf", "-V", root / "usr/bin/glisse")
    versions = re.findall(r"Name: GLIBC_([0-9.]+)", info)
    glibc = max(versions, key=lambda v: tuple(map(int, v.split("."))))
    size = output("du", "-sk", "--apparent-size", root / "usr").split()[0]
    template = (HERE / "debian/control").read_text()
    control = template.replace("@VERSION@", value).replace("@SIZE@", size).replace("@GLIBC@", glibc)
    metadata = root / "DEBIAN"
    metadata.mkdir()
    (metadata / "control").write_text(control)
    paths = sorted(p.relative_to(root) for p in (root / "usr").rglob("*") if p.is_file())
    with (metadata / "md5sums").open("w") as sums:
        run("md5sum", *paths, cwd=root, stdout=sums)
    artifact = work / f"glisse_{value}-1_amd64.deb"
    run("dpkg-deb", "--root-owner-group", "--build", root, artifact)
    return artifact


def rpm(work, value):
    run(
        "rpmbuild", "-bb", "--quiet",
        "--define", f"_topdir {work}",
        "--define", f"_dbpath {work}/rpmdb",
        "--define", f"glisse_version {value}",
        HERE / "glisse.spec",
    )
    return work / f"RPMS/x86_64/glisse-{value}-1.x86_64.rpm"


def appimage(work, value):
    artifact = work / f"Glisse-{value}-x86_64.AppImage"
    run(HERE / "appimage.py", work / "SOURCES/usr", artifact, APP_ID)
    return artifact


def main():
    parser = argparse.ArgumentParser(description="Package and test a prebuilt Glisse binary")
    parser.add_argument("--binary", type=Path, default=ROOT / "target/release/glisse")
    parser.add_argument("--out", type=Path, default=ROOT / "dist")
    parser.add_argument("--formats", nargs="+", choices=FORMATS, default=FORMATS)
    parser.add_argument("--tag", help="Require this tag to match the package version")
    args = parser.parse_args()
    value = version(args.tag)
    os.umask(0o022)
    os.environ["LC_ALL"] = "C.UTF-8"
    with tempfile.TemporaryDirectory(prefix="glisse-") as temp:
        work = Path(temp)
        usr = work / "SOURCES/usr"
        stage(args.binary.resolve(strict=True), usr)
        standalone = work / f"glisse-{value}-x86_64-linux"
        run("install", "-m755", usr / "bin/glisse", standalone)
        artifacts = [usr / f"lib/udev/rules.d/{RULE}", standalone]
        for name, builder in (("deb", deb), ("rpm", rpm), ("appimage", appimage)):
            if name in args.formats:
                artifact = builder(work, value)
                run(HERE / "verify.sh", usr, artifact, value)
                artifacts.append(artifact)
        args.out.mkdir(parents=True, exist_ok=True)
        checksums = []
        for artifact in artifacts:
            dest = args.out / artifact.name
            shutil.copy(artifact, dest)
            with dest.open("rb") as stream:
                digest = hashlib.file_digest(stream, "sha256").hexdigest()
            checksums.append(f"{digest}  {dest.name}\n")
        (args.out / "SHA256SUMS").write_text("".join(checksums))
        run("sha256sum", "--check", "SHA256SUMS", cwd=args.out)


if __name__ == "__main__":
    main()

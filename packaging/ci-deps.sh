#!/bin/sh
set -eu

grep -qx 'VERSION_CODENAME=trixie' /etc/os-release
export DEBIAN_FRONTEND=noninteractive
apt-get update -qq
apt-get install -y --no-install-recommends \
    pkg-config libgtk-4-dev librsvg2-common librsvg2-bin dconf-gsettings-backend libglib2.0-bin \
    binutils python3 curl ca-certificates rpm cpio dpkg-dev squashfs-tools \
    desktop-file-utils appstream udev shellcheck

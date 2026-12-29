#!/bin/sh
set -eu

if [ "$#" -gt 2 ] || [ "$(id -u)" = 0 ]; then
    echo "Usage (rootless): $0 [glisse [output-directory]]" >&2
    exit 2
fi
root=$(dirname "$(realpath "$0")")/..
stage=$(mktemp -d)
trap 'rm -rf -- "$stage"' EXIT
cp -R "$root/packaging" "$root/Cargo.toml" "$root/LICENSE" "$root/70-atk-a9.rules" "$stage/"
install -Dm644 "$root/assets/mark.svg" "$stage/assets/mark.svg"
install -m755 "${1:-$root/target/release/glisse}" "$stage/glisse"

out=${2:-$root/dist}
set --
if [ -n "${APPIMAGE_RUNTIME:-}" ]; then
    cp "$APPIMAGE_RUNTIME" "$stage/runtime-x86_64"
    set -- --network=none --env APPIMAGE_RUNTIME=/work/runtime-x86_64
fi

image=localhost/glisse-packaging:trixie
podman build --layers -t "$image" "$root/packaging"
podman run --rm --userns=keep-id --security-opt=no-new-privileges \
    -v "$stage:/work:Z" "$@" "$image" packaging/build.py --binary glisse

mkdir -p "$out"
cp "$stage/dist/"* "$out/"

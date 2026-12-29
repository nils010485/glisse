#!/bin/sh
set -eu

if [ "$#" -gt 1 ]; then
    echo "Usage: $0 [glisse]" >&2
    exit 2
fi
if [ "$#" -eq 1 ]; then
    binary=$(realpath -e -- "$1")
fi
cd "$(dirname "$0")"
if [ "$#" -eq 0 ]; then
    cargo build --locked --release --bin glisse
    binary=${CARGO_TARGET_DIR:-target}/release/glisse
fi

id=io.github.glisseapp.Glisse
bin=$HOME/.local/bin
data=${XDG_DATA_HOME:-$HOME/.local/share}
install -Dm755 "$binary" "$bin/glisse"
install -Dm644 assets/mark.svg "$data/icons/hicolor/scalable/apps/$id.svg"
mkdir -p "$data/applications"
exec_path=$(printf '%s' "$bin/glisse" | sed 's/["`$\\]/\\&/g; s/\\/\\\\/g; s/%/%%/g')
GLISSE_EXEC=$exec_path awk '/^Exec=/ { print "Exec=\"" ENVIRON["GLISSE_EXEC"] "\""; next } 1' \
    "packaging/$id.desktop" > "$data/applications/$id.desktop"
case ${LC_ALL:-${LC_MESSAGES:-${LANG:-}}} in
    fr*) echo "Glisse est disponible dans le menu des applications." ;;
    es*) echo "Glisse está disponible en el menú de aplicaciones." ;;
    *) echo "Glisse is available from the applications menu." ;;
esac

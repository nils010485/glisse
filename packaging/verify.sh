#!/usr/bin/env bash
set -euo pipefail

usr=$1
package=$2
version=$3
work=$(mktemp -d "${TMPDIR:-/tmp}/Glisse test.XXXXXXXX")
trap 'rm -rf -- "$work"' EXIT
cd "$work"

case $package in
    *.deb)
        [[ $(dpkg-deb -f "$package" Package) == glisse ]]
        [[ $(dpkg-deb -f "$package" Version) == "$version-1" ]]
        [[ $(dpkg-deb -f "$package" Architecture) == amd64 ]]
        dpkg-deb -f "$package" Depends | grep -F 'libgtk-4-1 (>= 4.16)'
        dpkg-deb --raw-extract "$package" .
        md5sum --check --quiet DEBIAN/md5sums
        ;;
    *.rpm)
        [[ $(rpm --dbpath "$work/rpmdb" -qp --qf '%{NAME}-%{VERSION}-%{RELEASE}.%{ARCH}' "$package") == "glisse-$version-1.x86_64" ]]
        [[ $(rpm --dbpath "$work/rpmdb" -qp --qf '%{LICENSE}' "$package") == GPL-3.0-or-later ]]
        rpm --dbpath "$work/rpmdb" -qpR "$package" > requires
        grep -Fx 'gtk4 >= 4.16' requires
        grep -F 'libgtk-4.so.1' requires
        rpm2cpio "$package" | cpio --quiet --extract --make-directories --no-absolute-filenames
        ;;
    *.AppImage)
        "$package" --appimage-extract-and-run --help >/dev/null
        "$package" --appimage-extract >/dev/null
        cd squashfs-root
        test -f .DirIcon
        test -f io.github.glisseapp.Glisse.desktop
        test -f usr/lib/libgtk-4.so.1
        test -f usr/share/glib-2.0/schemas/gschemas.compiled
        for lang in es fr; do
            catalog=usr/share/locale/$lang/LC_MESSAGES/gtk40.mo
            cmp "/$catalog" "$catalog"
        done
        env -u APPDIR -u LD_LIBRARY_PATH -u XDG_DATA_DIRS ./AppRun --help >/dev/null
        (
            export LD_LIBRARY_PATH="$PWD/usr/lib"
            export GDK_PIXBUF_MODULE_FILE="$work/loaders.cache"
            usr/bin/gdk-pixbuf-query-loaders "$PWD"/usr/lib/pixbuf/*.so > "$GDK_PIXBUF_MODULE_FILE"
            for icon in io.github.glisseapp.Glisse.svg .DirIcon; do
                gdk-pixbuf-thumbnailer -s 64 "$icon" "$work/$icon.png"
                test -s "$work/$icon.png"
            done
        )
        ;;
    *) exit 2 ;;
esac

while IFS= read -r -d '' src; do
    dest=usr/${src#"$usr"/}
    cmp "$src" "$dest"
    [[ $(stat -c %a "$src") == "$(stat -c %a "$dest")" ]]
done < <(find "$usr" -type f -print0)
usr/bin/glisse --help >/dev/null

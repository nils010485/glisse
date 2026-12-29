# Glisse — paquets Linux et Windows

## Linux x86_64

Depuis la racine du projet, avec Podman rootless et un binaire de confiance déjà compilé :

```sh
./packaging/container.sh target/release/glisse dist
(cd dist && sha256sum --strict -c SHA256SUMS)
cmp 70-atk-a9.rules dist/70-atk-a9.rules
./dist/Glisse-0.1.0-x86_64.AppImage --appimage-extract-and-run --help
```

La première commande prépare et conserve l’image locale `localhost/glisse-packaging:trixie` (Debian 13, GTK 4.18). Elle ne monte pas le projet : seuls les fichiers de packaging, le manifeste, la licence, la règle, l’icône et une copie de l’exécutable passent en staging. Aucun appel à Cargo. Pour reconstruire le binaire séparément : `cargo build --locked --release --bin glisse` avec Rust ≥ 1.92 et GTK ≥ 4.16 de développement. `installer.sh` est indépendant des paquets et réservé à l’installation utilisateur.

Avec les outils déjà présents, sans conteneur :

```sh
./packaging/build.py --binary target/release/glisse --out dist --formats deb rpm
```

Utiliser Python ≥ 3.11, Bash, GNU coreutils, binutils, pkg-config et GTK ≥ 4.16, desktop-file-utils, appstreamcli, udevadm avec `verify`, dpkg-deb, rpmbuild, rpm2cpio et cpio. Pour les trois formats, omettre `--formats deb rpm` dans le builder Debian 13 amd64. `ci-deps.sh` installe les dépendances **dans le conteneur uniquement** ; ne pas le lancer sur l’hôte. Choisir un répertoire de sortie vide pour ne pas mélanger différentes versions. `SHA256SUMS` couvre les fichiers de la dernière génération.

### Contrôles et exécution

- `build.py` lit la version stable dans `Cargo.toml`, vérifie l’ELF et les métadonnées, puis `verify.sh` extrait chaque paquet, contrôle ses dépendances et compare les fichiers communs et leurs modes. Les tests `--help` n’accèdent pas à la souris.
- DEB amd64 (Debian 13 ou compatible) et RPM x86_64 (Fedora récente) : GTK ≥ 4.16, prise en charge SVG, règle dans `/usr/lib/udev/rules.d/`. Le DEB calcule le minimum glibc depuis l’ELF ; le RPM conserve les dépendances ELF automatiques. Ne pas installer les deux formats ensemble.
- L’AppImage type 2 embarque GTK, ses schémas, Adwaita, les catalogues `gtk40.mo` français et espagnol, GdkPixbuf avec PNG et chargeur SVG, dconf et les bibliothèques nécessaires hors glibc, chargeur système et runtimes GCC/C++. Cible : bureau x86_64 récent avec glibc ≥ 2.38 pour la pile testée, polices et pilotes de l’hôte. Les dépendances et notices figurent sous `usr/share/doc/` dans l’image. `AppRun` conserve `APPIMAGE`, expose `APPDIR` et `TEXTDOMAINDIR`, et recrée le cache SVG pour le chemin de montage courant. La sélection des traductions propres à GTK dépend aussi de la locale et du répertoire lié au domaine `gtk40` par l’application ou la distribution.
- Le runtime AppImage `20251108` est téléchargé depuis GitHub et vérifié par SHA-256 dans `appimage.py`. Avec l’image Podman déjà en cache, définir `APPIMAGE_RUNTIME=/chemin/runtime-x86_64` pour empaqueter hors ligne avec le même contrôle. Après téléchargement, rétablir le droit d’exécution (`chmod +x Glisse-*.AppImage`). Sans FUSE, utiliser `--appimage-extract-and-run` avant les options de Glisse. L’AppImage ne modifie pas udev : voir [USB.md](USB.md) et la règle livrée à côté.

## Windows x64

L’installateur NSIS cible Windows 10 et 11 x64. Il installe Glisse dans `%LOCALAPPDATA%\Programs\Glisse`, crée un raccourci dans Démarrer et enregistre la désinstallation dans les paramètres Windows. Pas de service, de pilote supplémentaire ou de droits administrateur. Pour mettre à jour ou désinstaller, quittez Glisse via l’icône de la zone de notification. Profils et préférences sont conservés. Le fichier n’est pas signé avec Authenticode.

Depuis PowerShell, avec [rustup](https://rustup.rs/) et [MSYS2](https://www.msys2.org/) à jour :

```powershell
rustup toolchain install stable-x86_64-pc-windows-gnu --profile minimal --component clippy
```

Dans le terminal **MSYS2 UCRT64**, à la racine du projet :

```bash
pacman -S --needed mingw-w64-ucrt-x86_64-{gcc,pkgconf,gtk4,librsvg,adwaita-icon-theme,python,nsis}
export PATH="$PATH:$(cygpath -u "$USERPROFILE")/.cargo/bin"
export RUSTUP_TOOLCHAIN=stable-x86_64-pc-windows-gnu
unset MINGW_CHOST
gdk-pixbuf-query-loaders --update-cache
target=x86_64-pc-windows-gnu
cargo clippy --locked --target "$target" --all-targets -- -D warnings
cargo test --locked --release --target "$target"
cargo build --locked --release --target "$target"
python packaging/build_windows.py --prefix "$(cygpath -w /ucrt64)"
(cd dist && sha256sum --strict --check SHA256SUMS-windows)
```

Le script résout les DLL de l’exécutable et des chargeurs d’images, ajoute les schémas GTK, les icônes, les traductions et les notices, puis génère `dist/Glisse-<version>-windows-x86_64-setup.exe`. Ne distribuez pas `glisse.exe` seul. L’option `/S` installe ou désinstalle silencieusement. Pour vérifier le matériel en lecture seule depuis PowerShell :

```powershell
& "$env:LOCALAPPDATA\Programs\Glisse\bin\glisse.exe" --status | Out-Host
```

## GitHub Actions

`.github/workflows/ci.yml` : push de branche, PR ou tag `v*`. Formatage, Clippy, tests, compilations release et artefacts `glisse-linux-x86_64` et `glisse-windows-x86_64` (14 jours). Une seconde machine Ubuntu 24.04 teste l’AppImage sans montage. Le job Windows vérifie l’installation, `--help` et la désinstallation sans MSYS2 dans le `PATH`. Pour un tag uniquement, `--tag` impose `vX.Y.Z` égal à la version Cargo. Seul le dernier job reçoit `contents: write` ; il réutilise les fichiers testés pour créer un **brouillon** GitHub Release, sans checkout ni exécution du binaire. Aucun secret à configurer.

Glisse est distribué sous [GPL-3.0-or-later](../LICENSE). Les paquets incluent la licence de l’application. Les dépendances conservent leurs licences respectives. Avant de publier le brouillon, vérifier les fichiers de la version et les obligations de redistribution des dépendances. Les sommes SHA-256 ne sont pas des signatures.

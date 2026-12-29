%global debug_package %{nil}
%global _build_id_links none
%global _buildhost localhost
%global source_date_epoch_from_changelog 0
%global __os_install_post %{nil}

Name:           glisse
Version:        %{glisse_version}
Release:        1
Summary:        Unofficial settings utility for ATK mice
Summary(fr):    Utilitaire de réglage non officiel pour les souris ATK
Summary(es):    Herramienta no oficial para configurar ratones ATK
License:        GPL-3.0-or-later
URL:            https://github.com/nils010485/glisse
ExclusiveArch:  x86_64
Requires:       gtk4 >= 4.16
Requires:       librsvg2
Requires:       systemd-udev

%description
Adjust sensitivity, polling rate, button assignments and profiles over USB
or with the 2.4 GHz receiver. Includes a udev rule for the configuration
interface of the mouse and receiver.

%description -l fr
Réglez la sensibilité, la fréquence, les boutons et les profils par USB
ou avec le récepteur 2,4 GHz. Inclut une règle udev pour l’interface
de configuration de la souris et du récepteur.

%description -l es
Ajusta la sensibilidad, la frecuencia de sondeo, los botones y los perfiles
por USB o con el receptor de 2,4 GHz. Incluye una regla udev para la interfaz
de configuración del ratón y del receptor.

%install
mkdir -p "%{buildroot}"
cp -a "%{_sourcedir}/usr" "%{buildroot}/"

%files
%{_bindir}/glisse
%{_prefix}/lib/udev/rules.d/70-atk-a9.rules
%{_datadir}/applications/io.github.glisseapp.Glisse.desktop
%{_datadir}/icons/hicolor/scalable/apps/io.github.glisseapp.Glisse.svg
%{_datadir}/metainfo/io.github.glisseapp.Glisse.metainfo.xml
%dir %{_datadir}/doc/glisse
%doc %{_datadir}/doc/glisse/USB.md
%license %{_datadir}/doc/glisse/copyright
%license %{_datadir}/doc/glisse/LICENSE

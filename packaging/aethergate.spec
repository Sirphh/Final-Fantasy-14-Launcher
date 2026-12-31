%global _build_id_links none
# The standard interface works without Qt, so Qt is only recommended. DNF installs it
# by default.
%global __requires_exclude_from ^%{_bindir}/aethergate-qml$

Name:           aethergate
Version:        %{aethergate_version}
Release:        1
Summary:        Native FINAL FANTASY XIV launcher front end
License:        MIT
URL:            https://github.com/Sirphh/Final-Fantasy-14-Launcher
Requires:       libfontconfig.so.1()(64bit), libvulkan.so.1()(64bit), libwayland-client.so.0()(64bit)
# Qt's libraries, QML modules, image formats and its Wayland and X11 platform plugins.
Recommends:     qt6-qtbase-gui%{?_isa}, qt6-qtdeclarative%{?_isa}, qt6-qtwayland%{?_isa}
Recommends:     ca-certificates, /usr/bin/xdg-open, xdg-desktop-portal, xkeyboard-config

%description
Aethergate starts FINAL FANTASY XIV through your configured external launcher.

%install
mkdir -p "%{buildroot}"
cp -a "%{aethergate_files}/." "%{buildroot}/"

%files
%{_bindir}/ffxiv-native-launcher
%{_bindir}/aethergate-qml
%dir %{_datadir}/aethergate
%{_datadir}/aethergate/package-format
%{_datadir}/applications/aethergate.desktop
%{_datadir}/icons/hicolor/scalable/apps/aethergate.svg
%license %{_licensedir}/aethergate/LICENSE

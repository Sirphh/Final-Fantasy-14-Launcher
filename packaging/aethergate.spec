%global _build_id_links none

Name:           aethergate
Version:        %{aethergate_version}
Release:        1
Summary:        Native FINAL FANTASY XIV launcher front end
License:        MIT
URL:            https://github.com/Sirphh/Final-Fantasy-14-Launcher
Requires:       libfontconfig.so.1()(64bit), libvulkan.so.1()(64bit), libwayland-client.so.0()(64bit)
Recommends:     /usr/bin/curl, xdg-desktop-portal, xkeyboard-config

%description
Aethergate starts FINAL FANTASY XIV through your configured external launcher.

%install
mkdir -p "%{buildroot}"
cp -a "%{aethergate_files}/." "%{buildroot}/"

%files
%{_bindir}/ffxiv-native-launcher
%dir %{_datadir}/aethergate
%{_datadir}/aethergate/package-format
%{_datadir}/applications/aethergate.desktop
%{_datadir}/icons/hicolor/scalable/apps/aethergate.svg
%license %{_licensedir}/aethergate/LICENSE

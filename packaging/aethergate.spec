%global _build_id_links none

Name:           %{aethergate_id}
Version:        %{aethergate_version}
Release:        1
Summary:        %{aethergate_summary}
License:        MIT
URL:            https://github.com/Sirphh/Final-Fantasy-14-Launcher
%if "%{aethergate_id}" == "aethergate-qml"
# Qt's libraries are found automatically. These add the QML modules, image
# formats and the Wayland and X11 platform plugins that load at runtime.
Requires:       qt6-qtbase-gui%{?_isa}, qt6-qtdeclarative%{?_isa}, qt6-qtwayland%{?_isa}
Recommends:     /usr/bin/curl, /usr/bin/xdg-open
%else
Requires:       libfontconfig.so.1()(64bit), libvulkan.so.1()(64bit), libwayland-client.so.0()(64bit)
Recommends:     /usr/bin/curl, xdg-desktop-portal, xkeyboard-config
%endif

%description
Aethergate starts FINAL FANTASY XIV through your configured external launcher.

%install
mkdir -p "%{buildroot}"
cp -a "%{aethergate_files}/." "%{buildroot}/"

%files
%{_bindir}/%{aethergate_executable}
%dir %{_datadir}/%{aethergate_id}
%{_datadir}/%{aethergate_id}/package-format
%{_datadir}/applications/%{aethergate_id}.desktop
%{_datadir}/icons/hicolor/scalable/apps/%{aethergate_id}.svg
%license %{_licensedir}/%{aethergate_id}/LICENSE

Name:           tuxmouse
Version:        0.1.0
Release:        5%{?dist}
Summary:        Linux configuration tool for the Redragon M811 RGB Pro mouse

License:        GPL-3.0-or-later
URL:            https://github.com/tuxmouse/tuxmouse
# Create with scripts/build-rpm.sh (add --vendor for an offline-buildable tarball)
Source0:        %{name}-%{version}.tar.gz

BuildRequires:  cargo
BuildRequires:  rust >= 1.85
BuildRequires:  gcc
BuildRequires:  gcc-c++
BuildRequires:  make
BuildRequires:  pkgconfig
BuildRequires:  pkgconfig(libudev)
BuildRequires:  systemd-devel
BuildRequires:  systemd-rpm-macros
BuildRequires:  desktop-file-utils
BuildRequires:  libappstream-glib
BuildRequires:  appstream
BuildRequires:  qt6-qtbase-devel
BuildRequires:  qt6-qtdeclarative-devel
BuildRequires:  qt6-qtsvg-devel
BuildRequires:  kf6-kirigami-devel
BuildRequires:  kf6-kstatusnotifieritem-devel
BuildRequires:  kf6-kdbusaddons-devel

Requires:       hicolor-icon-theme
Requires:       systemd-udev
Requires:       qt6-qtdeclarative
Requires:       qt6-qtsvg
Requires:       kf6-kirigami
Requires:       kf6-kirigami-addons
Requires:       kf6-kstatusnotifieritem
Requires:       kf6-kdbusaddons
Recommends:     kf6-qqc2-desktop-style

%description
TuxMouse configures the Redragon M811 RGB Pro wireless gaming mouse (wired or
through the 2.4 GHz dongle) on Linux: DPI stages, polling rate, RGB lighting,
button remapping and macros. The GUI is a Qt 6 / Kirigami application with a
system tray icon (battery level, close-to-tray, start on login). Includes the
tuxmousectl command-line tool and a udev rule granting the logged-in user
access to the device.

%prep
%autosetup -n %{name}-%{version}
# Use vendored crates when the tarball ships them, otherwise rely on the network.
if [ -d vendor ]; then
mkdir -p .cargo
cat >> .cargo/config.toml <<'CFG'

[source.crates-io]
replace-with = "vendored-sources"

[source.vendored-sources]
directory = "vendor"
CFG
fi

%build
export CARGO_HOME="%{_builddir}/.cargo-home"
OFFLINE=""; [ -d vendor ] && OFFLINE="--offline"
make build PREFIX=%{_prefix} CARGO_FLAGS="--locked $OFFLINE"

%install
make install DESTDIR=%{buildroot} PREFIX=%{_prefix} UDEVDIR=%{_udevrulesdir}

%check
export CARGO_HOME="%{_builddir}/.cargo-home"
export QT_QPA_PLATFORM=offscreen
export XDG_CONFIG_HOME="%{_builddir}/xdg-config"
export XDG_RUNTIME_DIR="%{_builddir}/xdg-runtime"
mkdir -p "$XDG_CONFIG_HOME" "$XDG_RUNTIME_DIR"; chmod 700 "$XDG_RUNTIME_DIR"
OFFLINE=""; [ -d vendor ] && OFFLINE="--offline"
cargo test --release --locked --workspace $OFFLINE
desktop-file-validate %{buildroot}%{_datadir}/applications/io.github.tuxmouse.TuxMouse.desktop
appstream-util validate-relax --nonet %{buildroot}%{_metainfodir}/io.github.tuxmouse.TuxMouse.metainfo.xml

%post
udevadm trigger --subsystem-match=hidraw --action=change >/dev/null 2>&1 || :

%files
%license LICENSE
%doc %{_docdir}/%{name}
%{_bindir}/tuxmouse
%{_bindir}/tuxmousectl
%{_udevrulesdir}/70-tuxmouse.rules
%{_datadir}/applications/io.github.tuxmouse.TuxMouse.desktop
%{_metainfodir}/io.github.tuxmouse.TuxMouse.metainfo.xml
%{_datadir}/icons/hicolor/*/apps/io.github.tuxmouse.TuxMouse*

%changelog
* Thu Dec 24 2026 TuxMouse contributors <noreply@example.invalid> - 0.1.0-5
- Check tray battery and sleep status every 5 seconds

* Wed Dec 23 2026 TuxMouse contributors <noreply@example.invalid> - 0.1.0-4
- Custom colours for Steady and Breathing lighting
- Stop listing the underside Off/On/Eco switch as a button
- Reconnect, profile saving and command line fixes

* Mon Dec 21 2026 TuxMouse contributors <noreply@example.invalid> - 0.1.0-3
- Extend the rear RGB strip and check tray battery and sleep status every 20 seconds

* Mon Dec 21 2026 TuxMouse contributors <noreply@example.invalid> - 0.1.0-2
- Update the M811 artwork, battery tray icon and penguin logo

* Sun Dec 20 2026 TuxMouse contributors <noreply@example.invalid> - 0.1.0-1
- Initial package
- Qt 6 / Kirigami GUI (rewrite of the GTK prototype)
- System tray icon with battery level, close-to-tray, start on login and
  single-instance handling

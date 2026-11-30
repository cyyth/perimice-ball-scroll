# Packages the binary CI already built; no %{?dist} so one RPM serves every Fedora release
# (library deps are picked up automatically by soname).
%global debug_package %{nil}

Name:           perimice-ball-scroll
Version:        %{ver}
Release:        1
Summary:        Scroll with the trackball of a Perixx PERIMICE-822
License:        MIT
URL:            https://github.com/cyyth/perimice-ball-scroll
ExclusiveArch:  x86_64

%description
Top bar app: a mouse button turns trackball motion into scrolling.

%install
install -Dm755 %{_sourcedir}/target/release/perimice-ball-scroll %{buildroot}%{_bindir}/perimice-ball-scroll
install -Dm644 %{_sourcedir}/data/io.github.cyyth.PerimiceBallScroll.desktop %{buildroot}%{_datadir}/applications/io.github.cyyth.PerimiceBallScroll.desktop
install -Dm644 %{_sourcedir}/data/io.github.cyyth.PerimiceBallScroll.svg %{buildroot}%{_datadir}/icons/hicolor/scalable/apps/io.github.cyyth.PerimiceBallScroll.svg
install -Dm644 %{_sourcedir}/data/70-perimice-ball-scroll.rules %{buildroot}%{_prefix}/lib/udev/rules.d/70-perimice-ball-scroll.rules

%post
udevadm control --reload || :
udevadm trigger --action=add --subsystem-match=input --subsystem-match=misc --subsystem-match=hidraw || :

%postun
udevadm control --reload || :

%files
%{_bindir}/perimice-ball-scroll
%{_datadir}/applications/io.github.cyyth.PerimiceBallScroll.desktop
%{_datadir}/icons/hicolor/scalable/apps/io.github.cyyth.PerimiceBallScroll.svg
%{_prefix}/lib/udev/rules.d/70-perimice-ball-scroll.rules

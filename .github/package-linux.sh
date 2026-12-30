#!/usr/bin/env bash
set -euo pipefail
name=UnThinkingChess
dir="$name-linux-$ARCH"
version=$(awk -F'"' '/^version =/ {print $2;exit}' app/Cargo.toml)
mkdir -p "$dir" release-assets
install -m755 "app/target/$TARGET/release/$name" "$dir/$name"
cp -r assets ext ext-ff tunnel LICENSE "$dir/"
tar -czf "release-assets/$dir.tar.gz" "$dir"
cp "$dir/$name" "release-assets/$dir"

root="$PWD/pkg"
mkdir -p "$root/usr/bin" "$root/usr/share/unthinkingchess" "$root/usr/share/applications"
cp "$dir/$name" "$root/usr/bin/"
cp -r assets ext ext-ff tunnel LICENSE "$root/usr/share/unthinkingchess/"
cat > "$root/usr/share/applications/unthinkingchess.desktop" <<DESKTOP
[Desktop Entry]
Type=Application
Name=UnThinkingChess
Exec=UnThinkingChess
Icon=/usr/share/unthinkingchess/assets/unthinkingchess.png
Categories=Game;BoardGame;
DESKTOP
mkdir -p "$root/DEBIAN"
cat > "$root/DEBIAN/control" <<CONTROL
Package: unthinkingchess
Version: $version-$GITHUB_RUN_NUMBER
Architecture: $DEB_ARCH
Maintainer: fadhlanel <fadhlanel@users.noreply.github.com>
Depends: libc6, libgcc-s1, libsdl2-2.0-0, xdg-utils
Description: UnThinkingChess desktop overlay and web board
CONTROL
dpkg-deb --build --root-owner-group "$root" "release-assets/$dir.deb"
dpkg-deb --info "release-assets/$dir.deb"
cat > unthinkingchess.spec <<SPEC
Name: unthinkingchess
Version: $version
Release: $GITHUB_RUN_NUMBER
Summary: UnThinkingChess desktop overlay and web board
License: MIT
Requires: xdg-utils
%description
Chess analysis with an SDL2 overlay and web board.
%install
mkdir -p %{buildroot}
cp -a "$root/usr" %{buildroot}/
%files
/usr/bin/UnThinkingChess
/usr/share/unthinkingchess
/usr/share/applications/unthinkingchess.desktop
SPEC
rpmbuild -bb --target "$RPM_ARCH" --define "_topdir $PWD/rpmbuild" unthinkingchess.spec
cp rpmbuild/RPMS/"$RPM_ARCH"/unthinkingchess-[0-9]*.rpm "release-assets/$dir.rpm"
rpm -qpi "release-assets/$dir.rpm"

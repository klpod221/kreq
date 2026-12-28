#!/usr/bin/env bash
# ------------------------------------------
# Package a built `kreq` release binary into native installers and archives.
# Usage: scripts/package-release.sh <linux|macos|windows> <target-triple> <asset-suffix> <version>
# Example: scripts/package-release.sh linux x86_64-unknown-linux-gnu linux-x86_64 0.1.0
# ------------------------------------------
set -euo pipefail

if [[ $# -ne 4 ]]; then
    echo "Usage: $0 <linux|macos|windows> <target-triple> <asset-suffix> <version>"
    exit 1
fi

PLATFORM="$1"
TARGET="$2"
SUFFIX="$3"
VERSION="$4"

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
BIN_DIR="$ROOT/target/$TARGET/release"
DIST="$ROOT/dist"
STAGE="$DIST/stage-$SUFFIX"
ARCHIVE_BASE="kreq-$VERSION-$SUFFIX"
RELEASE_DATE="$(date -u +%Y-%m-%d)"

rm -rf "$STAGE"
mkdir -p "$STAGE" "$DIST"
trap 'rm -rf "$STAGE"' EXIT

package_linux() {
    local deb_arch rpm_arch deb_version rpm_version rpm_release
    case "$SUFFIX" in
        *aarch64*|*arm64*)
            deb_arch="arm64"
            rpm_arch="aarch64"
            ;;
        *)
            deb_arch="amd64"
            rpm_arch="x86_64"
            ;;
    esac

    # Debian sorts prerelease versions using '~' (e.g. 0.1.0~beta.1 < 0.1.0)
    deb_version="${VERSION//-/\~}"
    # RPM disallows '-' in Version; split prerelease into Release (0.<pre> < 1)
    if [[ "$VERSION" == *-* ]]; then
        rpm_version="${VERSION%%-*}"
        rpm_release="0.${VERSION#*-}"
    else
        rpm_version="$VERSION"
        rpm_release="1"
    fi

    # 1. Portable tarball (also used by AUR kreq-bin and Flatpak CI)
    local tar_stage="$STAGE/tar"
    mkdir -p "$tar_stage"
    install -Dm755 "$BIN_DIR/kreq" "$tar_stage/kreq"
    strip "$tar_stage/kreq" || true

    install -Dm644 "$ROOT/packaging/linux/com.klpod221.KReq.desktop" \
        "$tar_stage/share/applications/com.klpod221.KReq.desktop"
    install -Dm644 "$ROOT/packaging/linux/com.klpod221.KReq.metainfo.xml" \
        "$tar_stage/share/metainfo/com.klpod221.KReq.metainfo.xml"
    sed -i "s/@VERSION@/$VERSION/g; s/@DATE@/$RELEASE_DATE/g" \
        "$tar_stage/share/metainfo/com.klpod221.KReq.metainfo.xml"

    install -Dm644 "$ROOT/packaging/icons/kreq-256.png" \
        "$tar_stage/share/icons/hicolor/256x256/apps/com.klpod221.KReq.png"
    install -Dm644 "$ROOT/packaging/icons/kreq-512.png" \
        "$tar_stage/share/icons/hicolor/512x512/apps/com.klpod221.KReq.png"

    tar -czf "$DIST/$ARCHIVE_BASE.tar.gz" -C "$tar_stage" .

    # 2. Debian (.deb)
    if command -v dpkg-deb >/dev/null 2>&1; then
        local deb_dir="$STAGE/deb"
        mkdir -p "$deb_dir/DEBIAN" "$deb_dir/usr/bin" "$deb_dir/usr/share/doc/kreq"
        install -Dm755 "$tar_stage/kreq" "$deb_dir/usr/bin/kreq"
        cp -r "$tar_stage/share/." "$deb_dir/usr/share/"
        install -Dm644 "$ROOT/LICENSE" "$deb_dir/usr/share/doc/kreq/copyright"

        cat > "$deb_dir/DEBIAN/control" <<EOF
Package: kreq
Version: $deb_version
Section: devel
Priority: optional
Architecture: $deb_arch
Maintainer: klpod221 <klpod221@gmail.com>
Depends: libc6, libgcc-s1, libfontconfig1, libxcb1, libxkbcommon0, libxkbcommon-x11-0, libwayland-client0
Homepage: https://github.com/klpod221/kreq
Description: Pure-Rust GPUI API client with collections, environments, and multi-format importers
EOF
        dpkg-deb --build --root-owner-group "$deb_dir" "$DIST/KReq_${VERSION}_${deb_arch}.deb"
    fi

    # 3. RPM (.rpm)
    if command -v rpmbuild >/dev/null 2>&1; then
        local rpm_top="$STAGE/rpmbuild"
        mkdir -p "$rpm_top"/{BUILD,RPMS,SOURCES,SPECS,SRPMS}
        cat > "$rpm_top/SPECS/kreq.spec" <<EOF
Name:           KReq
Version:        $rpm_version
Release:        $rpm_release
Summary:        Pure-Rust GPUI API client
License:        GPL-3.0-or-later
URL:            https://github.com/klpod221/kreq
Requires:       fontconfig, libxcb, libxkbcommon, libxkbcommon-x11, wayland-client

%define _binary_payload w2.xzdio

%description
Pure-Rust GPUI API client with collections, environments, code generation, and multi-format importers.

%install
mkdir -p %{buildroot}/usr/bin %{buildroot}/usr/share %{buildroot}/usr/share/licenses/kreq
install -Dm755 "$tar_stage/kreq" %{buildroot}/usr/bin/kreq
cp -r "$tar_stage/share/." %{buildroot}/usr/share/
install -Dm644 "$ROOT/LICENSE" %{buildroot}/usr/share/licenses/kreq/LICENSE

%files
/usr/bin/kreq
/usr/share/applications/com.klpod221.KReq.desktop
/usr/share/metainfo/com.klpod221.KReq.metainfo.xml
/usr/share/icons/hicolor/256x256/apps/com.klpod221.KReq.png
/usr/share/icons/hicolor/512x512/apps/com.klpod221.KReq.png
/usr/share/licenses/kreq/LICENSE
EOF
        rpmbuild --define "_topdir $rpm_top" --target "$rpm_arch" -bb "$rpm_top/SPECS/kreq.spec"
        find "$rpm_top/RPMS" -name "*.rpm" -exec cp {} "$DIST/" \;
    fi

    # 4. AppImage (.AppImage)
    if [[ "${SKIP_APPIMAGE:-0}" != "1" ]]; then
        local appdir="$STAGE/KReq.AppDir"
        local tool="$STAGE/appimagetool"
        mkdir -p "$appdir/usr/bin" "$appdir/usr/share"
        install -Dm755 "$tar_stage/kreq" "$appdir/usr/bin/kreq"
        cp -r "$tar_stage/share/." "$appdir/usr/share/"
        cp "$tar_stage/share/applications/com.klpod221.KReq.desktop" "$appdir/com.klpod221.KReq.desktop"
        cp "$ROOT/packaging/icons/kreq-256.png" "$appdir/com.klpod221.KReq.png"
        cp "$ROOT/packaging/icons/kreq-256.png" "$appdir/.DirIcon"

        cat > "$appdir/AppRun" <<'EOF'
#!/usr/bin/env bash
HERE="$(dirname "$(readlink -f "$0")")"
exec "$HERE/usr/bin/kreq" "$@"
EOF
        chmod +x "$appdir/AppRun"

        wget -q "https://github.com/AppImage/appimagetool/releases/download/continuous/appimagetool-${rpm_arch}.AppImage" -O "$tool"
        chmod +x "$tool"
        ARCH="$rpm_arch" "$tool" --appimage-extract-and-run "$appdir" "$DIST/KReq_${VERSION}_${deb_arch}.AppImage"
    fi
}

package_macos() {
    local mac_arch
    case "$SUFFIX" in
        *aarch64*|*arm64*) mac_arch="aarch64" ;;
        *) mac_arch="x64" ;;
    esac

    local app="$STAGE/KReq.app"
    local iconset="$STAGE/KReq.iconset"
    mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources" "$iconset"

    install -m755 "$BIN_DIR/kreq" "$app/Contents/MacOS/kreq"

    for size in 16 32 64 128 256 512; do
        sips -z "$size" "$size" "$ROOT/app-icon.png" --out "$iconset/icon_${size}x${size}.png" >/dev/null
        sips -z $((size * 2)) $((size * 2)) "$ROOT/app-icon.png" --out "$iconset/icon_${size}x${size}@2x.png" >/dev/null
    done
    iconutil -c icns "$iconset" -o "$app/Contents/Resources/KReq.icns"
    rm -rf "$iconset"

    cat > "$app/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleName</key><string>KReq</string>
    <key>CFBundleDisplayName</key><string>KReq</string>
    <key>CFBundleIdentifier</key><string>com.klpod221.KReq</string>
    <key>CFBundleExecutable</key><string>kreq</string>
    <key>CFBundleIconFile</key><string>KReq</string>
    <key>CFBundlePackageType</key><string>APPL</string>
    <key>CFBundleVersion</key><string>$VERSION</string>
    <key>CFBundleShortVersionString</key><string>$VERSION</string>
    <key>LSMinimumSystemVersion</key><string>11.0</string>
    <key>NSHighResolutionCapable</key><true/>
    <key>LSApplicationCategoryType</key><string>public.app-category.developer-tools</string>
</dict>
</plist>
EOF

    # 1. .app.tar.gz bundle
    tar -czf "$DIST/KReq_${VERSION}_${mac_arch}.app.tar.gz" -C "$STAGE" KReq.app

    # 2. .dmg disk image with /Applications symlink
    local dmg_stage="$STAGE/dmg"
    mkdir -p "$dmg_stage"
    cp -R "$app" "$dmg_stage/KReq.app"
    ln -s /Applications "$dmg_stage/Applications"
    hdiutil create -volname "KReq" -srcfolder "$dmg_stage" -ov -format UDZO \
        "$DIST/KReq_${VERSION}_${mac_arch}.dmg"
}

package_windows() {
    local win_stage win_zip_out win_dist exe_win lic_win ico_win msi_version
    msi_version="${VERSION%%-*}"

    mkdir -p "$STAGE/zip"
    install -m755 "$BIN_DIR/kreq.exe" "$STAGE/zip/kreq.exe"
    install -m644 "$ROOT/LICENSE" "$STAGE/zip/LICENSE"

    win_stage="$(cygpath -w "$STAGE/zip")"
    win_zip_out="$(cygpath -w "$DIST/$ARCHIVE_BASE.zip")"
    powershell -NoProfile -Command "Compress-Archive -Path '$win_stage\\*' -DestinationPath '$win_zip_out' -Force"

    win_dist="$(cygpath -w "$DIST")"
    exe_win="$(cygpath -w "$BIN_DIR/kreq.exe")"
    lic_win="$(cygpath -w "$ROOT/LICENSE")"
    ico_win="$(cygpath -w "$ROOT/packaging/icons/kreq.ico")"

    # 2. NSIS installer (*_x64-setup.exe)
    if command -v makensis >/dev/null 2>&1; then
        cat > "$STAGE/kreq.nsi" <<EOF
!include "MUI2.nsh"
Name "KReq"
OutFile "$win_dist\\KReq_${VERSION}_x64-setup.exe"
InstallDir "\$PROGRAMFILES64\\KReq"
InstallDirRegKey HKLM "Software\\KReq" "Install_Dir"
RequestExecutionLevel admin
Unicode True

!define MUI_ICON "$ico_win"
!define MUI_UNICON "$ico_win"
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"

Section "KReq"
  SetOutPath "\$INSTDIR"
  File "$exe_win"
  File "$lic_win"
  CreateDirectory "\$SMPROGRAMS\\KReq"
  CreateShortCut "\$SMPROGRAMS\\KReq\\KReq.lnk" "\$INSTDIR\\kreq.exe" "" "\$INSTDIR\\kreq.exe" 0
  CreateShortCut "\$DESKTOP\\KReq.lnk" "\$INSTDIR\\kreq.exe" "" "\$INSTDIR\\kreq.exe" 0
  WriteRegStr HKLM "Software\\KReq" "Install_Dir" "\$INSTDIR"
  WriteRegStr HKLM "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\KReq" "DisplayName" "KReq"
  WriteRegStr HKLM "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\KReq" "DisplayVersion" "$VERSION"
  WriteRegStr HKLM "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\KReq" "Publisher" "klpod221"
  WriteRegStr HKLM "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\KReq" "UninstallString" '"\$INSTDIR\\uninstall.exe"'
  WriteUninstaller "\$INSTDIR\\uninstall.exe"
SectionEnd

Section "Uninstall"
  Delete "\$INSTDIR\\kreq.exe"
  Delete "\$INSTDIR\\LICENSE"
  Delete "\$INSTDIR\\uninstall.exe"
  RMDir "\$INSTDIR"
  Delete "\$SMPROGRAMS\\KReq\\KReq.lnk"
  RMDir "\$SMPROGRAMS\\KReq"
  Delete "\$DESKTOP\\KReq.lnk"
  DeleteRegKey HKLM "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\KReq"
  DeleteRegKey HKLM "Software\\KReq"
SectionEnd
EOF
        makensis "$(cygpath -w "$STAGE/kreq.nsi")"
    fi

    # 3. WiX v5 MSI installer (*_x64_en-US.msi)
    if command -v wix >/dev/null 2>&1; then
        cat > "$STAGE/kreq.wxs" <<EOF
<Wix xmlns="http://wixtoolset.org/schemas/v4/wxs">
  <Package Name="KReq"
           Manufacturer="klpod221"
           Version="$msi_version"
           UpgradeCode="9D4A6F12-3B7E-4C21-8E55-2F1A9C6D0101"
           Scope="perMachine">
    <MajorUpgrade DowngradeErrorMessage="A newer version of KReq is already installed." />
    <MediaTemplate EmbedCab="yes" />
    <Icon Id="KReqIcon" SourceFile="$ico_win" />
    <Property Id="ARPPRODUCTICON" Value="KReqIcon" />

    <StandardDirectory Id="ProgramFiles64Folder">
      <Directory Id="INSTALLFOLDER" Name="KReq" />
    </StandardDirectory>
    <StandardDirectory Id="ProgramMenuFolder">
      <Directory Id="AppProgramsFolder" Name="KReq" />
    </StandardDirectory>

    <Feature Id="MainFeature" Title="KReq" Level="1">
      <Component Id="MainExe" Directory="INSTALLFOLDER" Guid="E14B8C20-5A12-4F99-A201-7D3E6B4C0202">
        <File Id="KReqExe" Source="$exe_win" KeyPath="yes">
          <Shortcut Id="StartMenuShortcut"
                    Directory="AppProgramsFolder"
                    Name="KReq"
                    Icon="KReqIcon"
                    Advertise="yes" />
        </File>
        <File Id="LicenseFile" Source="$lic_win" />
      </Component>
      <Component Id="StartMenuCleanup" Directory="AppProgramsFolder" Guid="F72C3E41-8B90-4D33-B144-6A8E2C5D0303">
        <RemoveFolder Id="RemoveAppProgramsFolder" On="uninstall" />
        <RegistryValue Root="HKCU" Key="Software\\klpod221\\KReq" Name="installed" Type="integer" Value="1" KeyPath="yes" />
      </Component>
    </Feature>
  </Package>
</Wix>
EOF
        wix build -arch x64 -o "$win_dist\\KReq_${VERSION}_x64_en-US.msi" "$(cygpath -w "$STAGE/kreq.wxs")"
    fi
}

case "$PLATFORM" in
    linux) package_linux ;;
    macos) package_macos ;;
    windows) package_windows ;;
    *)
        echo "Unknown platform: $PLATFORM"
        exit 1
        ;;
esac

rm -rf "$STAGE"
echo "Packaged assets:"
ls -lh "$DIST"/

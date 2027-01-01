#!/usr/bin/env bash
# Build against the Ubuntu 24.04 glibc ABI. No runtime libraries are bundled.
set -euo pipefail
umask 022
[[ $(uname -m) == x86_64 ]] || { echo "An x86-64 builder is required." >&2; exit 1; }
version=$(python3 packaging/version.py)
for tool in rpmbuild dpkg-deb desktop-file-validate rpm2cpio cpio; do
    command -v "$tool" >/dev/null || { echo "Missing $tool" >&2; exit 1; }
done
mkdir -p target/compat dist
work=$(mktemp -d "$PWD/target/packages.XXXXXXXX")
trap 'rm -rf -- "$work"' EXIT
# The digest comes from noble/main/binary-amd64/Packages.
libc=libc6_2.39-0ubuntu8_amd64.deb
sha=af36c7ac770770fe3d3c10e85d6bc538e76e57570ba7db7d397fb9f654783ef3
if [[ ! -f target/compat/$libc ]]; then
    curl --fail --location --retry 3 "https://archive.ubuntu.com/ubuntu/pool/main/g/glibc/$libc" -o "$work/$libc"
    echo "$sha  $work/$libc" | sha256sum -c -
    mv "$work/$libc" target/compat/
fi
echo "$sha  target/compat/$libc" | sha256sum -c -
dpkg-deb -x "target/compat/$libc" "$work/runtime"
lib="$work/runtime/usr/lib/x86_64-linux-gnu"
ln -s libc.so.6 "$lib/libc.so"
ln -s libm.so.6 "$lib/libm.so"
AXIOLOG_LIBDIR="$lib" just build
stage="$work/root"
just prefix=/usr destdir="$stage" _install
desktop-file-validate "$stage"/usr/share/applications/*.desktop
binary="$stage/usr/bin/axiolog"
test "$("$binary" --version)" = "Axiolog $version"
required=$(readelf --version-info "$binary" | sed -n 's/.*Name: GLIBC_\([0-9.]*\) .*/\1/p' | sort -V | tail -1)
echo "Highest required glibc version: $required"
[[ -n "$required" ]] && [[ $(printf '%s\n' "$required" 2.39 | sort -V | tail -1) == 2.39 ]] || exit 1
if grep -aFq -e "$HOME/" -e "$PWD/" "$binary"; then
    echo "A local build path is embedded in the executable." >&2
    exit 1
fi

mkdir -p "$work/out"
for fedora in 44 45; do
    rpmbuild -bb packaging/axiolog.spec \
        --define "_binary_payload w6.zstdio" \
        --define "_tmppath $work" --define "source_date_epoch_from_changelog 0" \
        --define "_topdir $work/rpm" --define "_rpmdir $work/rpm/RPMS" \
        --define "_buildhost reproducible" --define "stage $stage" \
        --define "app_version $version" --define "dist .fc$fedora"
    rpm="axiolog-$version-1.fc$fedora.x86_64.rpm"
    mv "$work/rpm/RPMS/x86_64/$rpm" "$work/out/"
    test "$(rpm -qp --qf '%{NAME}-%{VERSION}-%{RELEASE}.%{ARCH}.rpm' "$work/out/$rpm")" = "$rpm"
    mkdir "$work/check$fedora"
    (cd "$work/check$fedora" && rpm2cpio "$work/out/$rpm" | cpio -idm --quiet)
    diff -r "$stage" "$work/check$fedora"
done

mkdir -p "$stage/DEBIAN"
sed "s/@VERSION@/$version/" packaging/control > "$stage/DEBIAN/control"
install -Dm644 LICENSE "$stage/usr/share/doc/axiolog/copyright"
deb="$work/out/axiolog_$version"_amd64.deb
dpkg-deb --root-owner-group -Zxz -z5 --build "$stage" "$deb"
test "$(dpkg-deb -f "$deb" Version)" = "$version"
dpkg-deb -x "$deb" "$work/checkdeb"
diff -r "$stage/usr" "$work/checkdeb/usr"
(cd "$work/out" && sha256sum *.rpm *.deb > SHA256SUMS)
mkdir -p "dist/$version"
mv "$work"/out/* "dist/$version/"
echo "Packages verified in dist/$version/"

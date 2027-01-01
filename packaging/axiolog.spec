Name:           axiolog
Version:        %{app_version}
Release:        1%{?dist}
Summary:        Local Markdown journal with searchable notes and tasks
License:        GPL-3.0-only
URL:            https://github.com/IllyaYalovyy/axiolog
ExclusiveArch:  x86_64
Requires:       xdg-utils
Requires:       libwayland-client
Requires:       vulkan-loader
Recommends:     mesa-vulkan-drivers

# The input is the stripped and tested Cargo executable.
%global debug_package %{nil}
%global __brp_strip %{nil}
%global __brp_strip_comment_note %{nil}
%global __brp_strip_lto %{nil}
%global _build_id_links none

%description
Capture notes in a daily journal, follow tasks back to their source and
find related facts and decisions. The vault consists of local Markdown files
and attachments.

%install
mkdir -p "%{buildroot}"
cp -a "%{stage}/usr" "%{buildroot}/"

%files
%license %{_datadir}/licenses/axiolog/LICENSE
%{_bindir}/axiolog
%{_datadir}/applications/io.github.illyayalovyy.axiolog.desktop
%{_datadir}/icons/hicolor/scalable/apps/io.github.illyayalovyy.axiolog.svg

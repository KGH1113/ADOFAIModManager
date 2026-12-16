import { execFileSync } from "node:child_process";
import { chmodSync, copyFileSync, mkdirSync, statSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { executable, icon, packageDesktop, product } from "./package-desktop.mjs";
import { checkPackageListing, normalizePackageModes } from "./package-modes.mjs";

const description = "ADOFAI Mod Manager desktop shell";
const desktop = `[Desktop Entry]
Type=Application
Name=${product}
Comment=${description}
Exec=${executable} %F
StartupWMClass=${executable}
Icon=${executable}
Terminal=false
Categories=Utility;
MimeType=application/zip;
`;

// Include dynamically loaded libraries for Vulkan, Wayland and font discovery.
const debDeps = [
  "libc6",
  "libgcc-s1",
  "libxcb1",
  "libxcb-xkb1",
  "libxkbcommon0",
  "libxkbcommon-x11-0",
  "libwayland-client0",
  "libwayland-cursor0",
  "libvulkan1",
  "libfontconfig1",
  "libfreetype6",
  "libdbus-1-3",
  "libssl3 | libssl3t64",
  "zlib1g",
  "libicu70 | libicu72 | libicu74 | libicu76 | libicu78",
];
const rpmLibs = [
  "libc.so.6",
  "libgcc_s.so.1",
  "libxcb.so.1",
  "libxcb-xkb.so.1",
  "libxkbcommon.so.0",
  "libxkbcommon-x11.so.0",
  "libwayland-client.so.0",
  "libwayland-cursor.so.0",
  "libvulkan.so.1",
  "libfontconfig.so.1",
  "libfreetype.so.6",
  "libdbus-1.so.3",
  "libssl.so.3",
  "libz.so.1",
];

function normalize(tree, extras = []) {
  normalizePackageModes(tree, [
    join(tree, "usr/bin", executable),
    join(tree, "usr/bin/UMMInstallerEngine"),
    ...extras,
  ]);
}

function inspect(format, dest) {
  const run = (tool, ...args) => execFileSync(tool, args, { encoding: "utf8" });
  if (format === "deb") return run("dpkg-deb", "--contents", dest);
  if (format === "rpm")
    return run("rpm", "-qp", "--queryformat", "[%{FILEMODES:perms} %{FILENAMES}\\n]", dest);
  const offset = run(dest, "--appimage-offset").trim();
  if (!/^\d+$/.test(offset)) throw new Error("Invalid AppImage offset");
  return run("unsquashfs", "-ll", "-offset", offset, dest);
}

function deb(tree, dest, version) {
  mkdirSync(join(tree, "DEBIAN"));
  writeFileSync(
    join(tree, "DEBIAN/control"),
    `Package: ${executable}
Version: ${version}
Architecture: amd64
Maintainer: kgh
Priority: optional
Section: utils
Depends: ${debDeps.join(", ")}
Recommends: pkexec | policykit-1, zenity | kdialog, xdg-desktop-portal
Description: ${description}
`,
  );
  normalize(tree);
  execFileSync("dpkg-deb", ["--root-owner-group", "-Zxz", "-z4", "--build", tree, dest], {
    stdio: "inherit",
  });
}

function rpm(tree, dest, version, stage) {
  normalize(tree);
  const top = join(stage, "rpmbuild");
  for (const dir of ["BUILD", "RPMS", "SOURCES", "SPECS", "SRPMS", "BUILDROOT"])
    mkdirSync(join(top, dir), { recursive: true });
  const spec = join(top, "SPECS", "amm.spec");
  writeFileSync(
    spec,
    `%global debug_package %{nil}
%global _build_id_links none
%global __os_install_post %{nil}
Name: ${executable}
Epoch: 0
Version: ${version}
Release: 1
Summary: ${description}
License: LicenseRef-Unknown
BuildArch: x86_64
AutoReqProv: no
Requires: ${rpmLibs.map((lib) => lib + "()(64bit)").join(", ")}, libicu
Recommends: polkit, zenity, xdg-desktop-portal

%description
${description}

%install
mkdir -p "%{buildroot}"
cp -a "$AMM_TREE/usr" "%{buildroot}/"

%files
%defattr(-,root,root,-)
/usr/bin/${executable}
/usr/bin/UMMInstallerEngine
"/usr/lib/${product}"
"/usr/share/applications/${product}.desktop"
/usr/share/icons/hicolor/*/apps/${executable}.png
`,
  );
  execFileSync("rpmbuild", ["--define", `_topdir ${top}`, "-bb", spec], {
    stdio: "inherit",
    env: { ...process.env, AMM_TREE: tree },
  });
  copyFileSync(join(top, "RPMS", "x86_64", `${executable}-${version}-1.x86_64.rpm`), dest);
}

function appImage(tree, dest, png) {
  writeFileSync(
    join(tree, "AppRun"),
    `#!/bin/sh
exec "$APPDIR/usr/bin/${executable}" "$@"
`,
    { mode: 0o755 },
  );
  copyFileSync(png, join(tree, `${executable}.png`));
  writeFileSync(join(tree, `${executable}.desktop`), desktop);
  normalize(tree, [join(tree, "AppRun")]);
  execFileSync(process.env.APPIMAGETOOL || "appimagetool", [tree, dest], {
    stdio: "inherit",
    env: { ...process.env, ARCH: "x86_64", APPIMAGE_EXTRACT_AND_RUN: "1" },
  });
}

packageDesktop("linux", ({ version, stage, out, populate }) => {
  const base = `ADOFAI.Mod.Manager_${version}_amd64`;
  for (const [format, name] of [
    ["deb", `${base}.deb`],
    ["rpm", `ADOFAI.Mod.Manager-${version}-1.x86_64.rpm`],
    ["appimage", `${base}.AppImage`],
  ]) {
    const tree = join(stage, format);
    const usr = join(tree, "usr");
    const resources = join(usr, "lib", product);
    populate(join(usr, "bin"), resources);
    writeFileSync(join(resources, "install-format"), format + "\n");
    const share = join(usr, "share");
    mkdirSync(join(share, "applications"), { recursive: true });
    writeFileSync(join(share, "applications", `${product}.desktop`), desktop);
    let png;
    for (const size of [32, 128, 256]) {
      const dir = join(
        share,
        "icons/hicolor",
        `${size}x${size}${size === 256 ? "@2" : ""}`,
        "apps",
      );
      mkdirSync(dir, { recursive: true });
      png = join(dir, executable + ".png");
      execFileSync("convert", [icon, "-resize", `${size}x${size}`, png]);
    }
    const dest = join(out, name);
    if (format === "deb") deb(tree, dest, version);
    else if (format === "rpm") rpm(tree, dest, version, stage);
    else appImage(tree, dest, png);
    chmodSync(dest, format === "appimage" ? 0o755 : 0o644);
    const count = checkPackageListing(inspect(format, dest));
    console.log(`${dest} (${statSync(dest).size} bytes, ${count} readable files)`);
  }
});

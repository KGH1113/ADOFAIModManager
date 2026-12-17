import { execFileSync } from "node:child_process";
import { existsSync, statSync } from "node:fs";
import { join } from "node:path";
import { icon, packageDesktop, root } from "./package-desktop.mjs";

packageDesktop("win32", ({ stage, out, version, populate }) => {
  const files = join(stage, "files");
  populate(files, files);
  const destination = join(out, `ADOFAI.Mod.Manager_${version}_x64-setup.exe`);
  const makensis =
    process.env.MAKENSIS ||
    [
      join(process.env["ProgramFiles(x86)"], "NSIS/makensis.exe"),
      join(process.env.LOCALAPPDATA, "tauri/NSIS/makensis.exe"),
    ].find(existsSync) ||
    "makensis";
  execFileSync(
    "powershell.exe",
    [
      "-NoProfile",
      "-NonInteractive",
      "-Command",
      `
    $ErrorActionPreference = "Stop"
    Add-Type -AssemblyName System.Drawing
    $image = [System.Drawing.Image]::FromFile($env:AMM_ICON)
    $bitmap = [System.Drawing.Bitmap]::new($image, 64, 64)
    $icon = [System.Drawing.Icon]::FromHandle($bitmap.GetHicon())
    $file = [System.IO.File]::Create($env:AMM_ICO)
    try { $icon.Save($file) } finally { $file.Dispose() }
  `,
    ],
    { stdio: "inherit", env: { ...process.env, AMM_ICON: icon, AMM_ICO: join(files, "AMM.ico") } },
  );
  execFileSync(
    makensis,
    [
      "/V3",
      `/DVERSION=${version}`,
      `/DFILES=${files}`,
      `/DOUTPUT=${destination}`,
      join(root, "packaging/package-windows.nsi"),
    ],
    { stdio: "inherit" },
  );
  console.log(`${destination} (${statSync(destination).size} bytes)`);
});

import { chmodSync, lstatSync, readdirSync } from "node:fs";
import { join } from "node:path";

// Only touch the private staging tree. Never infer executable bits from a
// checkout, archive extractor or restrictive build umask.
export function normalizePackageModes(root, executables) {
  const programs = new Set(executables);
  function visit(path) {
    const stat = lstatSync(path);
    if (stat.isDirectory()) {
      chmodSync(path, 0o755);
      for (const name of readdirSync(path)) visit(join(path, name));
    } else if (stat.isFile()) {
      chmodSync(path, programs.delete(path) ? 0o755 : 0o644);
    } else {
      throw new Error("Unexpected package entry: " + path);
    }
  }
  visit(root);
  if (programs.size) throw new Error("Missing package executable: " + [...programs].join(", "));
}

// dpkg-deb --contents, rpm FILEMODES:perms and unsquashfs -ll all
// start each member with an ls-style mode. Symlinks have no access mode.
export function checkPackageListing(listing) {
  let files = 0;
  for (const line of listing.split("\n")) {
    if (!/^[-d][rwxstST-]{9}\s/.test(line)) continue;
    const mode = line.slice(0, 10);
    if (mode[0] === "-") files++;
    if (mode !== "drwxr-xr-x" && mode !== "-rw-r--r--" && mode !== "-rwxr-xr-x")
      throw new Error("Invalid package permissions: " + line);
  }
  if (!files) throw new Error("No regular files in package listing");
  return files;
}

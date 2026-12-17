/**
 * Writes the list that installed copies of VELORA read to find a new version.
 * Usage: node scripts/update-manifest.mjs <folder with packages and their .sig files> <version>
 */
import { readdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const [folder, version] = process.argv.slice(2);
const RELEASES = "https://github.com/Jerophin123/velora/releases/download";
const PACKAGES = {
  "windows-x86_64-nsis": `VELORA_${version}_x64-setup.exe`,
  "windows-x86_64-msi": `VELORA_${version}_x64_en-US.msi`,
  "windows-aarch64-nsis": `VELORA_${version}_arm64-setup.exe`,
  "windows-aarch64-msi": `VELORA_${version}_arm64_en-US.msi`,
  "darwin-x86_64-app": `VELORA_${version}_x64.app.tar.gz`,
  "darwin-aarch64-app": `VELORA_${version}_aarch64.app.tar.gz`,
  "linux-x86_64-appimage": `VELORA_${version}_amd64.AppImage`,
  "linux-aarch64-appimage": `VELORA_${version}_aarch64.AppImage`,
};

const files = new Set(readdirSync(folder));
const platforms = {};
for (const [target, name] of Object.entries(PACKAGES)) {
  if (!files.has(name)) throw new Error(`${name} is missing`);
  const signature = readFileSync(join(folder, `${name}.sig`), "utf8").trim();
  const text = Buffer.from(signature, "base64").toString();
  // Installed copies refuse a signature that was not made for this version.
  if (!text.includes(`version:${version}`))
    throw new Error(
      `the signature of ${name} does not name version ${version}`,
    );
  platforms[target] = { signature, url: `${RELEASES}/v${version}/${name}` };
}
const list = { version, pub_date: new Date().toISOString(), platforms };
writeFileSync(
  join(folder, "updates.json"),
  `${JSON.stringify(list, null, 2)}\n`,
);
console.log(`updates.json lists ${Object.keys(platforms).length} packages`);

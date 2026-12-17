// Collects the licences of everything VELORA ships, with their texts, for Settings → Legal.
// `node scripts/licences.mjs` writes the list, `--check` says whether it is up to date.
import { execSync } from "node:child_process";
import { existsSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "..");
const OUTPUT = join(ROOT, "apps/desktop/src/features/legal/thirdParty.json");
const TARGETS = [
  "x86_64-pc-windows-msvc",
  "x86_64-unknown-linux-gnu",
  "aarch64-apple-darwin",
  "x86_64-apple-darwin",
];
const FILES = /^(licen[cs]e|copying|notice|unlicense|copyright)/i;

const run = (command) =>
  execSync(command, {
    cwd: ROOT,
    encoding: "utf8",
    maxBuffer: 1 << 28,
    stdio: ["ignore", "pipe", "inherit"],
  });

const texts = [];
/** The number of a text. The same text in another package is stored once. */
function textIndex(text) {
  const clean = text
    .replaceAll("\r\n", "\n")
    .replace(/[ \t]+$/gm, "")
    .trim();
  const index = texts.indexOf(clean);
  return index === -1 ? texts.push(clean) - 1 : index;
}

/** Every file in a package that states its terms. */
function textsIn(folder) {
  const inside = (path) =>
    readdirSync(path, { withFileTypes: true }).flatMap((entry) => {
      if (
        entry.isFile() &&
        FILES.test(entry.name) &&
        !/\.(rs|js|json)$/.test(entry.name)
      ) {
        return [join(path, entry.name)];
      }
      const nested = entry.isDirectory() && /^licen[cs]es?$/i.test(entry.name);
      return nested ? inside(join(path, entry.name)) : [];
    });
  return inside(folder)
    .sort()
    .map((path) => textIndex(readFileSync(path, "utf8")))
    .filter((index, at, all) => all.indexOf(index) === at);
}

function crates() {
  const { packages } = JSON.parse(
    run("cargo metadata --format-version 1 --locked"),
  );
  const shipped = new Set();
  for (const target of TARGETS) {
    const tree = `cargo tree --locked -p velora-desktop-shell -e normal --target ${target} --prefix none`;
    for (const line of run(tree).split("\n")) {
      const [name, version] = line.split(" ");
      if (version) shipped.add(`${name}@${version.slice(1)}`);
    }
  }
  return packages
    .filter((one) => one.source && shipped.has(`${one.name}@${one.version}`))
    .map((one) => ({
      name: one.name,
      version: one.version,
      kind: "Rust",
      licence: one.license ?? "See the text",
      url: one.repository ?? `https://crates.io/crates/${one.name}`,
      texts: textsIn(dirname(one.manifest_path)),
      authors: one.authors,
    }))
    .map(({ authors, ...one }) =>
      one.texts.length > 0 || authors.length === 0 ? one : { ...one, authors },
    );
}

function npmPackages() {
  const command = "pnpm --filter @velora/desktop licenses list --prod --json";
  const listed = Object.values(JSON.parse(run(command))).flat();
  const entry = (name, version, licence, url, folder) => ({
    name,
    version,
    kind: licence.startsWith("OFL") ? "Font" : "JavaScript",
    licence,
    url: url ?? `https://www.npmjs.com/package/${name}`,
    texts: textsIn(folder),
  });
  const found = listed.flatMap((one) =>
    one.paths.map((path, index) =>
      entry(
        one.name,
        one.versions[index] ?? one.versions[0],
        one.license,
        one.homepage,
        path,
      ),
    ),
  );
  // Its base styles are part of the interface, although it is only needed for building.
  const require = createRequire(join(ROOT, "apps/desktop/package.json"));
  const folder = dirname(require.resolve("tailwindcss/package.json"));
  const { name, version, license, homepage } = JSON.parse(
    readFileSync(join(folder, "package.json"), "utf8"),
  );
  return [...found, entry(name, version, license, homepage, folder)];
}

const packages = [...crates(), ...npmPackages()]
  .filter((one, at, all) => {
    const same = (other) =>
      other.name === one.name && other.version === one.version;
    return all.findIndex(same) === at;
  })
  .sort((a, b) =>
    a.name < b.name ? -1 : a.name > b.name ? 1 : a.version < b.version ? -1 : 1,
  );
const content = `${JSON.stringify({ packages, texts })}\n`;

if (process.argv.includes("--check")) {
  const stored = existsSync(OUTPUT) ? readFileSync(OUTPUT, "utf8") : "";
  if (stored !== content) {
    console.error(
      "The list of licences is out of date. Run: node scripts/licences.mjs",
    );
    process.exit(1);
  }
} else {
  writeFileSync(OUTPUT, content);
  const without = packages.filter((one) => one.texts.length === 0);
  console.log(
    `${packages.length} packages, ${texts.length} texts, ${content.length} bytes`,
  );
  console.log(
    `Without a text of their own: ${without.map((one) => one.name).join(", ")}`,
  );
}

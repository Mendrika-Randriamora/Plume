#!/usr/bin/env node
/**
 * Génère THIRD-PARTY-LICENSES.txt à partir des dépendances réellement
 * utilisées : paquets npm de production et crates Rust compilées.
 *
 * Usage : npm run licenses [-- --strict]
 *
 * --strict renvoie un code d'erreur si une licence incompatible avec une
 * distribution sous MIT est détectée. Sans --strict, la génération réussit
 * mais signale les licences à vérifier dans le fichier et dans la console.
 */
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { existsSync, readFileSync, readdirSync, writeFileSync } from "node:fs";
import { basename, dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("..", import.meta.url));
const strict = process.argv.includes("--strict");
const today = new Date().toISOString().slice(0, 10);

// Licences permissives compatibles avec une redistribution sous MIT. Les
// obligations d'attribution sont conservées dans les textes intégraux.
const ALLOWED = new Set([
  "0BSD",
  "Apache-2.0",
  "Apache-2.0 WITH LLVM-exception",
  "BlueOak-1.0.0",
  "BSD-2-Clause",
  "BSD-3-Clause",
  "BSD-4-Clause",
  "CC-BY-4.0",
  "CC0-1.0",
  "CDLA-Permissive-2.0",
  "ISC",
  "MIT",
  "MIT-0",
  "MPL-2.0",
  "Python-2.0",
  "Unicode-3.0",
  "Unlicense",
  "Zlib",
]);

// Licences compatibles mais soumises à des conditions particulières
// (attribution renforcée, copyleft fichier par fichier…) à relire avant publication.
const REVIEW = new Set(["CC-BY-4.0", "MPL-2.0", "Unicode-3.0", "CDLA-Permissive-2.0"]);

const texts = [];
const byHash = new Map();

function addText(content) {
  if (!content) return null;
  const normalized = content.trim().replace(/\r\n/g, "\n");
  const hash = createHash("sha256").update(normalized).digest("hex");
  if (byHash.has(hash)) return byHash.get(hash);
  const id = `L${texts.length + 1}`;
  byHash.set(hash, id);
  texts.push({ id, content: normalized });
  return id;
}

function cleanToken(token) {
  return token.replace(/[()]/g, " ").replace(/\s+/g, " ").trim();
}

/** Une expression SPDX est compatible si au moins une branche `OR` l'est. */
function classify(license) {
  if (!license || license === "UNKNOWN") return "review";
  let compatible = false;
  for (const alternative of license.split(/\s+OR\s+|\s*\/\s*/)) {
    const tokens = alternative.split(/\s+AND\s+/).map(cleanToken).filter(Boolean);
    if (!tokens.length || !tokens.every((token) => ALLOWED.has(token))) continue;
    compatible = true;
    if (tokens.every((token) => !REVIEW.has(token))) return "ok";
  }
  return compatible ? "review" : "incompatible";
}

function licenseFiles(dir) {
  if (!existsSync(dir)) return [];
  try {
    return readdirSync(dir)
      .filter((name) => /^(licen[cs]e|copying|notice)([-._]|$)/i.test(name))
      .filter((name) => !name.endsWith(".json"))
      .sort((a, b) => a.localeCompare(b));
  } catch {
    return [];
  }
}

function readLicense(dir, declaredFile) {
  const candidates = declaredFile
    ? [join(dir, declaredFile)]
    : licenseFiles(dir).map((name) => join(dir, name));
  for (const candidate of candidates) {
    try {
      const content = readFileSync(candidate, "utf8");
      if (content.trim().length > 20) return content;
    } catch {
      /* fichier absent ou illisible : on essaie le suivant */
    }
  }
  return null;
}

function npmPackages() {
  const lock = JSON.parse(readFileSync(join(root, "package-lock.json"), "utf8"));
  const result = [];
  for (const [location, entry] of Object.entries(lock.packages ?? {})) {
    if (!location.startsWith("node_modules/")) continue;
    const name = location.slice(location.lastIndexOf("node_modules/") + "node_modules/".length);
    const license =
      typeof entry.license === "string"
        ? entry.license
        : entry.license?.type ?? "UNKNOWN";
    const raw = readLicense(join(root, location), null);
    result.push({
      name,
      version: entry.version ?? "?",
      license,
      url: entry.homepage ?? entry.repository?.url ?? `https://www.npmjs.com/package/${name}`,
      textId: addText(raw),
    });
  }
  return result.sort((a, b) => a.name.localeCompare(b.name));
}

function rustPackages() {
  let metadata;
  try {
    const output = execFileSync(
      "cargo",
      ["metadata", "--manifest-path", join(root, "src-tauri/Cargo.toml"), "--format-version", "1", "--locked"],
      { encoding: "utf8", maxBuffer: 64 * 1024 * 1024 },
    );
    metadata = JSON.parse(output);
  } catch (error) {
    console.error(`⚠ cargo metadata indisponible : ${error.message}`);
    return [];
  }

  const byId = new Map(metadata.packages.map((pkg) => [pkg.id, pkg]));
  const rootPkg = metadata.packages.find(
    (pkg) => pkg.name === "plume" && pkg.manifest_path.endsWith("src-tauri/Cargo.toml"),
  );
  const nodes = new Map(metadata.resolve.nodes.map((node) => [node.id, node]));
  const reached = new Set();
  const queue = rootPkg ? [rootPkg.id] : [];
  while (queue.length) {
    const id = queue.shift();
    if (reached.has(id)) continue;
    reached.add(id);
    for (const dep of nodes.get(id)?.deps ?? []) {
      // Les dépendances de développement ne sont pas distribuées.
      if (dep.dep_kinds.every((kind) => kind.kind === "dev")) continue;
      queue.push(dep.pkg);
    }
  }

  const result = [];
  for (const id of reached) {
    const pkg = byId.get(id);
    if (!pkg || pkg === rootPkg) continue;
    const dir = dirname(pkg.manifest_path);
    const raw = readLicense(dir, pkg.license_file ?? null);
    result.push({
      name: pkg.name,
      version: pkg.version,
      license: pkg.license || "UNKNOWN",
      url: pkg.repository || `https://crates.io/crates/${pkg.name}`,
      textId: addText(raw),
    });
  }
  return result.sort((a, b) => a.name.localeCompare(b.name));
}

function renderSection(title, packages) {
  const lines = [`## ${title} (${packages.length})`, ""];
  for (const pkg of packages) {
    lines.push(`### ${pkg.name}@${pkg.version} — ${pkg.license}`);
    lines.push(`Source : ${pkg.url}`);
    lines.push(pkg.textId ? `Texte intégral : ${pkg.textId}` : "Texte intégral : non disponible localement (voir la source).");
    lines.push("");
  }
  return lines;
}

function render() {
  const npm = npmPackages();
  const rust = rustPackages();
  const all = [
    ...npm.map((pkg) => ({ ...pkg, origin: "npm" })),
    ...rust.map((pkg) => ({ ...pkg, origin: "cargo" })),
  ];
  const incompatible = all.filter((pkg) => classify(pkg.license) === "incompatible");
  const review = all.filter((pkg) => classify(pkg.license) === "review");

  const lines = [
    "PLUME — LICENCES DES COMPOSANTS TIERS",
    "====================================",
    "",
    `Généré automatiquement le ${today} par npm run licenses.`,
    "Ne pas modifier à la main : relancer la commande après chaque mise à jour des dépendances.",
    "",
    `Dépendances recensées : ${npm.length} paquets npm de production, ${rust.length} crates Rust.`,
    `Licences à vérifier (conditions particulières) : ${review.length}.`,
    `Licences incompatibles avec une distribution sous MIT : ${incompatible.length}.`,
    "",
  ];

  if (incompatible.length) {
    lines.push("### ATTENTION — licences incompatibles", "");
    for (const pkg of incompatible) lines.push(`- ${pkg.origin} : ${pkg.name}@${pkg.version} (${pkg.license})`);
    lines.push("");
  }
  if (review.length) {
    lines.push("### À vérifier — conditions particulières", "");
    for (const pkg of review) lines.push(`- ${pkg.origin} : ${pkg.name}@${pkg.version} (${pkg.license})`);
    lines.push("");
  }

  lines.push(...renderSection("Paquets npm (production)", npm), "");
  lines.push(...renderSection("Crates Rust (dépendances compilées)", rust), "");
  lines.push(`## Textes des licences (${texts.length})`, "");
  for (const text of texts) {
    lines.push(`### ${text.id}`, "", text.content, "");
  }

  return { content: `${lines.join("\n")}\n`, incompatible, review, npm, rust };
}

const result = render();
const file = join(root, "THIRD-PARTY-LICENSES.txt");
const previous = existsSync(file) ? readFileSync(file, "utf8") : null;
if (previous !== result.content) writeFileSync(file, result.content, "utf8");

console.log(
  `THIRD-PARTY-LICENSES.txt : ${result.npm.length} npm, ${result.rust.length} Rust, ${texts.length} textes uniques.`,
);
if (result.review.length) {
  console.error(`⚠ ${result.review.length} licence(s) à vérifier : ${result.review.map((p) => `${p.name} (${p.license})`).join(", ")}`);
}
if (result.incompatible.length) {
  console.error(
    `✗ ${result.incompatible.length} licence(s) incompatible(s) : ${result.incompatible.map((p) => `${p.name} (${p.license})`).join(", ")}`,
  );
  if (strict) process.exit(1);
}

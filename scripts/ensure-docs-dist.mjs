import { mkdirSync, writeFileSync } from "node:fs";

// Astro vide `docs/dist` à chaque build. Ce fichier sentinelle garantit que le
// dossier existe pour `cargo check` et pour la copie des ressources Tauri.
mkdirSync("docs/dist", { recursive: true });
writeFileSync("docs/dist/.gitkeep", "");

import { defineConfig } from "astro/config";

// Site statique : les fichiers produits sont servis par `plume doc`.
export default defineConfig({
  output: "static",
  outDir: "./dist",
  build: {
    format: "directory",
  },
  devToolbar: {
    enabled: false,
  },
});

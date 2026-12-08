import { defineCollection, z } from "astro:content";
import { glob } from "astro/loaders";

// Chaque page de l'application possède un fichier Markdown dédié.
const docs = defineCollection({
  loader: glob({ pattern: "**/*.md", base: "./src/content/docs" }),
  schema: z.object({
    title: z.string(),
    description: z.string(),
    order: z.number(),
  }),
});

export const collections = { docs };

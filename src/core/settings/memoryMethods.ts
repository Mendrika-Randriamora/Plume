import type { MemoryMethod } from "./store";

/** Clés i18n statiques : les templates dynamiques ne sont pas typés par i18next. */
export const MEMORY_METHOD_LABEL_KEYS = {
  rss: "processes.memoryMethods.rss",
  private: "processes.memoryMethods.private",
  pss: "processes.memoryMethods.pss",
} as const satisfies Record<MemoryMethod, string>;

export const MEMORY_METHOD_TITLE_KEYS = {
  rss: "settings.app.memoryMethod.options.rss.title",
  private: "settings.app.memoryMethod.options.private.title",
  pss: "settings.app.memoryMethod.options.pss.title",
} as const satisfies Record<MemoryMethod, string>;

export const MEMORY_METHOD_DESCRIPTION_KEYS = {
  rss: "settings.app.memoryMethod.options.rss.description",
  private: "settings.app.memoryMethod.options.private.description",
  pss: "settings.app.memoryMethod.options.pss.description",
} as const satisfies Record<MemoryMethod, string>;

import { isTauri } from "@tauri-apps/api/core";
import { openUrl } from "@tauri-apps/plugin-opener";

/**
 * Ouvre un lien dans le navigateur par défaut via le plugin Tauri opener.
 * Hors de la webview (npm run dev), on retombe sur le navigateur du système.
 * Seuls les schémas utiles à l'application sont acceptés.
 */
export async function openExternal(url: string): Promise<void> {
  const target = new URL(url);
  if (!["https:", "http:", "mailto:"].includes(target.protocol)) {
    throw new Error("unsupported URL scheme");
  }

  if (isTauri()) {
    await openUrl(target.toString());
    return;
  }

  window.open(target.toString(), "_blank", "noopener,noreferrer");
}

import { useSyncExternalStore } from "react";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { refreshApplications, uninstallApplication } from "./api";
import type { Application } from "./types";

/** Étapes envoyées par Rust pendant la désinstallation. */
export type UninstallStep = "removing" | "waiting" | "refreshing";

export type UninstallPhase = "idle" | "running" | "done" | "error";

export interface UninstallState {
  phase: UninstallPhase;
  step: UninstallStep | null;
  appName: string | null;
  error: string | null;
}

/** Charge utile de l'événement `applications-uninstall-step`. */
interface UninstallProgress {
  desktopId: string;
  name: string;
  step: UninstallStep;
}

const EMPTY: UninstallState = {
  phase: "idle",
  step: null,
  appName: null,
  error: null,
};

let state = EMPTY;
let busy = false;
const listeners = new Set<() => void>();

function publish(patch: Partial<UninstallState>) {
  state = { ...state, ...patch };
  for (const listener of listeners) listener();
}

export const getUninstall = () => state;

export function subscribeUninstall(listener: () => void) {
  listeners.add(listener);
  return () => {
    listeners.delete(listener);
  };
}

/** État partagé de la dernière désinstallation, pour la notification globale. */
export function useUninstall(): UninstallState {
  return useSyncExternalStore(subscribeUninstall, getUninstall);
}

function errorText(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}

/**
 * Désinstalle une application et suit chaque étape dans l'état partagé.
 *
 * Le parcours vit ici et non dans le composant de page : changer de page
 * démonte `ApplicationsPage`, mais laisse la désinstallation et sa
 * notification se terminer. Renvoie le nouvel inventaire, ou `null` si une
 * autre désinstallation est déjà en cours.
 */
export async function uninstallApplicationWithProgress(
  desktopId: string,
  appName: string,
): Promise<Application[] | null> {
  if (busy) return null;
  busy = true;

  // La première étape est publiée tout de suite : la notification apparaît
  // sans attendre l'événement Rust ni l'enregistrement du listener.
  publish({
    phase: "running",
    step: "removing",
    appName,
    error: null,
  });

  let unlisten: UnlistenFn | undefined;
  try {
    unlisten = await listen<UninstallProgress>(
      "applications-uninstall-step",
      ({ payload }) => {
        if (payload.desktopId !== desktopId) return;
        publish({ step: payload.step, appName: payload.name });
      },
    );

    await uninstallApplication(desktopId);

    publish({ step: "refreshing" });
    let applications: Application[] | null = null;
    try {
      applications = await refreshApplications();
    } catch {
      // La suppression a réussi : seule la mise à jour de l'inventaire a
      // échoué, la page retentera son propre chargement.
    }

    publish({ phase: "done", step: null });
    return applications;
  } catch (error) {
    publish({ phase: "error", step: null, error: errorText(error) });
    throw error;
  } finally {
    unlisten?.();
    busy = false;
  }
}

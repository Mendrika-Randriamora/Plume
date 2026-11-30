import { useSyncExternalStore } from "react";
import { applyUpdates, checkUpdates } from "./api";
import type { UpdateInfo } from "./types";

export type SystemUpdatePhase = "idle" | "checking" | "ready" | "updating" | "done";

export interface SystemUpdateState {
  phase: SystemUpdatePhase;
  info: UpdateInfo | null;
  error: string | null;
}

const EMPTY: SystemUpdateState = { phase: "idle", info: null, error: null };

let state = EMPTY;
let busy = false;
const listeners = new Set<() => void>();

function publish(patch: Partial<SystemUpdateState>) {
  state = { ...state, ...patch };
  for (const listener of listeners) listener();
}

export const getSystemUpdate = () => state;

export function subscribeSystemUpdate(listener: () => void) {
  listeners.add(listener);
  return () => {
    listeners.delete(listener);
  };
}

/**
 * État partagé de la recherche et de la mise à jour système.
 *
 * Les appels IPC vivent dans ce module et non dans le composant de page :
 * changer de page démonte `UpdatesPage`, mais laisse la requête se terminer.
 */
export function useSystemUpdate(): SystemUpdateState & {
  search: () => Promise<void>;
  update: () => Promise<void>;
} {
  const snapshot = useSyncExternalStore(subscribeSystemUpdate, getSystemUpdate);
  return { ...snapshot, search: searchSystemUpdates, update: applySystemUpdates };
}

/** Recherche des mises à jour, sans permettre deux lancements simultanés. */
export async function searchSystemUpdates() {
  if (busy) return;
  busy = true;
  publish({ phase: "checking", error: null });
  try {
    publish({ info: await checkUpdates(true), phase: "ready" });
  } catch (e) {
    publish({ error: (e as Error).message, phase: "idle" });
  } finally {
    busy = false;
  }
}

/**
 * Applique les mises à jour. Le garde-fou `busy` évite de lancer une seconde
 * mise à jour si l'utilisateur revient sur la page pendant le traitement.
 */
export async function applySystemUpdates() {
  if (busy) return;
  busy = true;
  publish({ phase: "updating", error: null });
  try {
    await applyUpdates();
    const current = state.info;
    publish({
      info: current ? { ...current, items: [] } : null,
      phase: "done",
    });
  } catch (e) {
    publish({
      error: (e as Error).message,
      phase: state.info ? "ready" : "idle",
    });
  } finally {
    busy = false;
  }
}

import { call } from "@/core/ipc";
import type { MemoryMethod } from "@/core/settings/store";
import type { ProcessDetails, ProcessInfo } from "./types";

export const listProcesses = () => call<ProcessInfo[]>("list_processes");

/** Mémoire calculée pour les seuls processus affichés (après filtre, tri et limite). */
export const processMemories = (pids: number[], method: MemoryMethod) =>
  call<Record<string, number>>("process_memories", { pids, method });

export const processDetails = (pid: number, method: MemoryMethod) =>
  call<ProcessDetails>("process_details", { pid, method });

export const stopProcess = (pid: number) => call<void>("stop_process", { pid });

export const restartProcess = (pid: number) =>
  call<void>("restart_process", { pid });

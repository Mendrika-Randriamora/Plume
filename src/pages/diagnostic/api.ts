import { call } from "@/core/ipc";
import type { DiagnosticReport, DiagnosticState } from "./types";

/** Erreur de délai avec le nombre de secondes restantes renvoyé par Rust. */
export class DiagnosticCooldownError extends Error {
  constructor(readonly remainingSecs: number) {
    super("diagnostic_cooldown");
    this.name = "DiagnosticCooldownError";
  }
}

export const getDiagnosticState = (cooldownSecs: number) =>
  call<DiagnosticState>("get_diagnostic_state", { cooldownSecs });

export async function startDiagnostic(
  durationSecs: number,
  cooldownSecs: number,
): Promise<void> {
  try {
    await call<void>("start_diagnostic", { durationSecs, cooldownSecs });
  } catch (error) {
    const message = error instanceof Error ? error.message : String(error);
    const match = /^diagnostic_cooldown:(\d+)$/.exec(message);
    if (match) {
      throw new DiagnosticCooldownError(Number(match[1]));
    }
    throw error;
  }
}

export const cancelDiagnostic = () => call<void>("cancel_diagnostic");

/** Relit un relevé existant et renvoie son résumé d'analyse. */
export const readDiagnosticReport = (file: string) =>
  call<DiagnosticReport>("read_diagnostic_report", { file });

/** Ouvre le dossier des relevés dans le gestionnaire de fichiers du système. */
export const openDiagnosticsFolder = (path: string) => call<void>("reveal", { path });

/** Ouvre le fichier JSON du relevé avec l'application associée par le système. */
export const openDiagnosticFile = (file: string) =>
  call<void>("open_diagnostic_file", { file });

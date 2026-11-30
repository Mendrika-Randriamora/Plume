import { useCallback, useEffect, useRef, useState } from "react";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { hasKey, translate } from "@/core/i18n";
import { useSettings } from "@/core/settings/SettingsProvider";
import {
  cancelDiagnostic,
  DiagnosticCooldownError,
  getDiagnosticState,
  startDiagnostic,
} from "./api";
import { formatRemaining } from "./format";
import type {
  DiagnosticCancelled,
  DiagnosticError,
  DiagnosticFinished,
  DiagnosticProgress,
  DiagnosticState,
} from "./types";

export type DiagnosticPhase = "idle" | "running" | "finished" | "cancelled" | "error";

export interface DiagnosticController {
  state: DiagnosticState | null;
  progress: DiagnosticProgress | null;
  result: DiagnosticFinished | null;
  error: string | null;
  phase: DiagnosticPhase;
  loading: boolean;
  cancelling: boolean;
  start: (durationSecs: number) => Promise<void>;
  cancel: () => Promise<void>;
  reset: () => void;
}

function errorMessage(code: string): string {
  const key = `errors.${code}`;
  return hasKey(key) ? translate(key) : translate("diagnostic.error.generic");
}

/** État, progression et actions du diagnostic, partagés par le bouton et la modale. */
export function useDiagnostic(): DiagnosticController {
  const [state, setState] = useState<DiagnosticState | null>(null);
  const [progress, setProgress] = useState<DiagnosticProgress | null>(null);
  const [result, setResult] = useState<DiagnosticFinished | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [phase, setPhase] = useState<DiagnosticPhase>("idle");
  const [loading, setLoading] = useState(true);
  const [cancelling, setCancelling] = useState(false);
  const alive = useRef(true);
  const refreshId = useRef(0);
  const { settings } = useSettings();
  const cooldownSecs = Math.max(0, Math.round(settings.diagnosticCooldownHours * 3600));
  const cooldownRef = useRef(cooldownSecs);
  cooldownRef.current = cooldownSecs;

  const refresh = useCallback(async () => {
    const requestId = ++refreshId.current;
    try {
      const next = await getDiagnosticState(cooldownRef.current);
      if (!alive.current || requestId !== refreshId.current) return;
      setState(next);
      if (next.running) {
        setPhase((current) => (current === "running" ? current : "running"));
        setProgress((current) => current ?? {
          elapsedSecs: next.runningElapsedSecs ?? 0,
          durationSecs: next.runningDurationSecs ?? 0,
          sampleCount: 0,
        });
      }
    } catch (caught) {
      if (alive.current && requestId === refreshId.current) setError((caught as Error).message);
    } finally {
      if (alive.current && requestId === refreshId.current) setLoading(false);
    }
  }, []);

  useEffect(() => {
    alive.current = true;
    void refresh();
    return () => {
      alive.current = false;
    };
  }, [cooldownSecs, refresh]);

  useEffect(() => {
    let disposed = false;
    const unlisteners: UnlistenFn[] = [];

    const add = async <T,>(event: string, handler: (payload: T) => void) => {
      const unlisten = await listen<T>(event, (message) => {
        if (!disposed) handler(message.payload);
      });
      if (disposed) unlisten();
      else unlisteners.push(unlisten);
    };

    void (async () => {
      await add<DiagnosticProgress>("diagnostic-progress", (payload) => {
        setProgress(payload);
        setPhase("running");
      });
      await add<DiagnosticFinished>("diagnostic-finished", (payload) => {
        setResult(payload);
        setProgress(null);
        setPhase("finished");
        void refresh();
      });
      await add<DiagnosticError>("diagnostic-error", (payload) => {
        setError(errorMessage(payload.code));
        setProgress(null);
        setPhase("error");
        void refresh();
      });
      await add<DiagnosticCancelled>("diagnostic-cancelled", () => {
        setProgress(null);
        setPhase("cancelled");
        void refresh();
      });
    })();

    return () => {
      disposed = true;
      for (const unlisten of unlisteners) unlisten();
    };
  }, [refresh]);

  // Le bouton réapparaît tout seul quand le délai expire, sans redémarrer.
  const cooldownActive = Boolean(
    state && !state.running && !state.canStart && state.cooldownRemainingSecs > 0,
  );

  useEffect(() => {
    if (!cooldownActive) return;

    const timer = window.setInterval(() => {
      setState((current) => {
        if (!current || current.running || current.canStart || current.lastCompletedAt === null) {
          return current;
        }
        const deadline = current.lastCompletedAt + current.cooldownSecs;
        const remaining = Math.max(0, Math.ceil(deadline - Date.now() / 1000));
        return {
          ...current,
          cooldownRemainingSecs: remaining,
          canStart: remaining === 0 || current.bypassCooldown,
        };
      });
    }, 1000);

    return () => window.clearInterval(timer);
  }, [cooldownActive]);

  const start = useCallback(
    async (durationSecs: number) => {
      setError(null);
      setResult(null);
      setProgress({ elapsedSecs: 0, durationSecs, sampleCount: 0 });
      setPhase("running");

      try {
        await startDiagnostic(durationSecs, cooldownRef.current);
        await refresh();
      } catch (caught) {
        if (caught instanceof DiagnosticCooldownError) {
          setError(
            translate("diagnostic.errors.cooldown", {
              remaining: formatRemaining(caught.remainingSecs),
            }),
          );
        } else {
          setError(caught instanceof Error ? caught.message : translate("diagnostic.error.generic"));
        }
        setProgress(null);
        setPhase("error");
        await refresh();
      }
    },
    [refresh],
  );

  const cancel = useCallback(async () => {
    setCancelling(true);
    try {
      await cancelDiagnostic();
    } catch (caught) {
      setError(caught instanceof Error ? caught.message : translate("diagnostic.error.generic"));
      setPhase("error");
    } finally {
      setCancelling(false);
    }
  }, []);

  const reset = useCallback(() => {
    setPhase("idle");
    setResult(null);
    setError(null);
    setProgress(null);
  }, []);

  return {
    state,
    progress,
    result,
    error,
    phase,
    loading,
    cancelling,
    start,
    cancel,
    reset,
  };
}

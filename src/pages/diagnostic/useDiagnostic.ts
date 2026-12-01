import { useCallback, useEffect, useRef, useState } from "react";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { hasKey, translate } from "@/core/i18n";
import {
  useNotifications,
  type NotificationInput,
} from "@/core/notifications/NotificationProvider";
import { useSettings } from "@/core/settings/SettingsProvider";
import {
  cancelDiagnostic,
  DiagnosticCooldownError,
  getDiagnosticState,
  openDiagnosticsFolder,
  readDiagnosticReport,
  startDiagnostic,
} from "./api";
import { fileName, formatDuration, formatRemaining } from "./format";
import type {
  DiagnosticCancelled,
  DiagnosticError,
  DiagnosticFinished,
  DiagnosticProgress,
  DiagnosticReport,
  DiagnosticState,
} from "./types";

export type DiagnosticPhase = "idle" | "running" | "finished" | "cancelled" | "error";

export interface DiagnosticController {
  state: DiagnosticState | null;
  progress: DiagnosticProgress | null;
  result: DiagnosticFinished | null;
  report: DiagnosticReport | null;
  error: string | null;
  phase: DiagnosticPhase;
  loading: boolean;
  reportLoading: boolean;
  cancelling: boolean;
  start: (durationSecs: number) => Promise<void>;
  cancel: () => Promise<void>;
  reset: () => void;
  loadReport: (file: string) => Promise<void>;
}

function errorMessage(code: string): string {
  const key = `errors.${code}`;
  return hasKey(key) ? translate(key) : translate("diagnostic.error.generic");
}

/** État, progression et actions du diagnostic, partagés par le bouton et la page. */
export function useDiagnosticController(): DiagnosticController {
  const [state, setState] = useState<DiagnosticState | null>(null);
  const [progress, setProgress] = useState<DiagnosticProgress | null>(null);
  const [result, setResult] = useState<DiagnosticFinished | null>(null);
  const [report, setReport] = useState<DiagnosticReport | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [phase, setPhase] = useState<DiagnosticPhase>("idle");
  const [loading, setLoading] = useState(true);
  const [reportLoading, setReportLoading] = useState(false);
  const [cancelling, setCancelling] = useState(false);
  const alive = useRef(true);
  const refreshId = useRef(0);
  const { settings } = useSettings();
  const cooldownSecs = Math.max(0, Math.round(settings.diagnosticCooldownHours * 3600));
  const cooldownRef = useRef(cooldownSecs);
  cooldownRef.current = cooldownSecs;
  const { notify, update: updateNotification } = useNotifications();
  const notificationId = useRef<string | null>(null);

  const showNotification = useCallback(
    (input: NotificationInput, terminal = false) => {
      if (notificationId.current) {
        updateNotification(notificationId.current, input);
      } else {
        notificationId.current = notify(input);
      }
      // Un résultat final reste affiché, mais le prochain relevé créera une
      // nouvelle bulle plutôt que de tenter de mettre à jour celle-ci.
      if (terminal) notificationId.current = null;
    },
    [notify, updateNotification],
  );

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
        showNotification({
          tone: "info",
          title: translate("diagnostic.progress.title"),
          message: translate("diagnostic.progress.remaining", {
            remaining: formatRemaining(Math.max(0, payload.durationSecs - payload.elapsedSecs)),
          }),
          busy: true,
          dismissible: false,
        });
      });
      await add<DiagnosticFinished>("diagnostic-finished", (payload) => {
        setResult(payload);
        setReport(payload.report);
        setProgress(null);
        setPhase("finished");
        showNotification(
          {
            tone: "success",
            title: translate("diagnostic.done.title"),
            message: fileName(payload.file),
            action: {
              label: translate("diagnostic.done.openFolder"),
              onClick: () => void openDiagnosticsFolder(payload.directory).catch(() => {}),
            },
            busy: false,
            dismissible: true,
          },
          true,
        );
        void refresh();
      });
      await add<DiagnosticError>("diagnostic-error", (payload) => {
        const message = errorMessage(payload.code);
        setError(message);
        setProgress(null);
        setPhase("error");
        showNotification(
          {
            tone: "error",
            title: translate("diagnostic.error.title"),
            message,
            busy: false,
            dismissible: true,
          },
          true,
        );
        void refresh();
      });
      await add<DiagnosticCancelled>("diagnostic-cancelled", () => {
        setProgress(null);
        setPhase("cancelled");
        showNotification(
          {
            tone: "warning",
            title: translate("diagnostic.cancelled.title"),
            message: translate("diagnostic.cancelled.text"),
            busy: false,
            dismissible: true,
          },
          true,
        );
        void refresh();
      });
    })();

    return () => {
      disposed = true;
      for (const unlisten of unlisteners) unlisten();
    };
  }, [refresh, showNotification]);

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
      setReport(null);
      setProgress({ elapsedSecs: 0, durationSecs, sampleCount: 0 });
      setPhase("running");
      showNotification({
        tone: "info",
        title: translate("diagnostic.progress.title"),
        message: translate("diagnostic.progress.remaining", {
          remaining: formatDuration(durationSecs),
        }),
        busy: true,
        dismissible: false,
      });

      try {
        await startDiagnostic(durationSecs, cooldownRef.current);
        await refresh();
      } catch (caught) {
        const message =
          caught instanceof DiagnosticCooldownError
            ? translate("diagnostic.errors.cooldown", {
                remaining: formatRemaining(caught.remainingSecs),
              })
            : caught instanceof Error
              ? caught.message
              : translate("diagnostic.error.generic");
        setError(message);
        setProgress(null);
        setPhase("error");
        showNotification(
          {
            tone: "error",
            title: translate("diagnostic.error.title"),
            message,
            busy: false,
            dismissible: true,
          },
          true,
        );
        await refresh();
      }
    },
    [refresh, showNotification],
  );

  const cancel = useCallback(async () => {
    setCancelling(true);
    try {
      await cancelDiagnostic();
    } catch (caught) {
      const message = caught instanceof Error ? caught.message : translate("diagnostic.error.generic");
      setError(message);
      setPhase("error");
      showNotification(
        {
          tone: "error",
          title: translate("diagnostic.error.title"),
          message,
          busy: false,
          dismissible: true,
        },
        true,
      );
    } finally {
      setCancelling(false);
    }
  }, [showNotification]);

  const reset = useCallback(() => {
    setPhase("idle");
    setResult(null);
    setReport(null);
    setError(null);
    setProgress(null);
  }, []);

  /** Relit le dernier relevé pour afficher son résumé sans nouvelle collecte. */
  const loadReport = useCallback(async (file: string) => {
    setReportLoading(true);
    setError(null);
    try {
      const next = await readDiagnosticReport(file);
      if (!alive.current) return;
      setResult(null);
      setReport(next);
      setPhase("finished");
    } catch (caught) {
      if (!alive.current) return;
      setError(
        caught instanceof Error
          ? caught.message
          : translate("diagnostic.report.loadFailed"),
      );
    } finally {
      if (alive.current) setReportLoading(false);
    }
  }, []);

  return {
    state,
    progress,
    result,
    report,
    error,
    phase,
    loading,
    reportLoading,
    cancelling,
    start,
    cancel,
    reset,
    loadReport,
  };
}

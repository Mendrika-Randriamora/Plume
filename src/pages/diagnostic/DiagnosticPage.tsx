import { useState } from "react";
import { useTranslation } from "react-i18next";
import {
  Button,
  Card,
  FileText,
  Loading,
  Meter,
  Notice,
  PageHeader,
  Square,
  SquarePlay,
} from "@/core/ui";
import { openDiagnosticFile, openDiagnosticsFolder } from "./api";
import { useDiagnostic } from "./DiagnosticProvider";
import { DiagnosticReportView } from "./DiagnosticReportView";
import { formatDuration } from "./format";

const MIN_DURATION = 10;
const MAX_DURATION = 300;

/** Page dédiée : lancement, progression puis résumé actionnable du relevé. */
export function DiagnosticPage() {
  const { t } = useTranslation();
  const [duration, setDuration] = useState(60);
  const [openError, setOpenError] = useState<string | null>(null);

  const {
    state,
    progress,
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
  } = useDiagnostic();

  const running = phase === "running" || Boolean(state?.running);
  const current = progress ?? {
    elapsedSecs: state?.runningElapsedSecs ?? 0,
    durationSecs: state?.runningDurationSecs ?? duration,
    sampleCount: 0,
  };
  const elapsed = Math.min(current.elapsedSecs, current.durationSecs);
  const remaining = Math.max(0, current.durationSecs - elapsed);
  const percent =
    current.durationSecs > 0
      ? Math.min(100, (elapsed / current.durationSecs) * 100)
      : 0;

  const openFile = async (file: string) => {
    setOpenError(null);
    try {
      await openDiagnosticFile(file);
    } catch (caught) {
      setOpenError(
        caught instanceof Error
          ? caught.message
          : t("diagnostic.report.file.openFailed"),
      );
    }
  };

  const openFolder = async (path: string) => {
    setOpenError(null);
    try {
      await openDiagnosticsFolder(path);
    } catch (caught) {
      setOpenError(
        caught instanceof Error
          ? caught.message
          : t("diagnostic.done.openFailed"),
      );
    }
  };

  const header = (
    <PageHeader
      title={t("diagnostic.title")}
      subtitle={
        report ? t("diagnostic.report.subtitle") : t("diagnostic.subtitle")
      }
    />
  );

  if (report) {
    return (
      <>
        {header}
        <DiagnosticReportView
          report={report}
          canStart={Boolean(state?.canStart)}
          cooldownRemainingSecs={state?.cooldownRemainingSecs ?? 0}
          openError={openError}
          onNew={reset}
          onOpenFile={() => void openFile(report.file)}
          onOpenFolder={() => void openFolder(report.file)}
        />
      </>
    );
  }

  if (loading) {
    return (
      <>
        {header}
        <Loading text={t("diagnostic.loading")} />
      </>
    );
  }

  if (running) {
    return (
      <>
        {header}
        <Card title={t("diagnostic.progress.title")}>
          <div className="diagnostic-progress">
            <div className="diagnostic-progress-head">
              <span className="muted small">
                {t("diagnostic.progress.samples", { count: current.sampleCount })}
              </span>
            </div>

            <Meter value={percent} />

            <div className="diagnostic-progress-head">
              <span>
                {t("diagnostic.progress.elapsed", {
                  elapsed: formatDuration(elapsed),
                  duration: formatDuration(current.durationSecs),
                })}
              </span>
              <span className="muted small">
                {t("diagnostic.progress.remaining", {
                  remaining: formatDuration(remaining),
                })}
              </span>
            </div>

            <p className="muted small">{t("diagnostic.progress.keepOpen")}</p>

            <div className="diagnostic-actions">
              <Button
                variant="ghost"
                icon={Square}
                busy={cancelling}
                onClick={() => void cancel()}
              >
                {t("diagnostic.cancel")}
              </Button>
            </div>
          </div>
        </Card>
      </>
    );
  }

  return (
    <>
      {header}

      {phase === "cancelled" && <Notice>{t("diagnostic.cancelled.text")}</Notice>}
      {error && <Notice>{error}</Notice>}

      <Card title={t("diagnostic.launch.title")} hint={t("diagnostic.launch.hint")}>
        <form
          className="diagnostic-form"
          onSubmit={(event) => {
            event.preventDefault();
            void start(duration);
          }}
        >
          <p className="muted small">{t("diagnostic.intro")}</p>

          <div className="diagnostic-duration">
            <div className="diagnostic-duration-head">
              <span>{t("diagnostic.duration.label")}</span>
              <strong className="diagnostic-duration-value">
                {formatDuration(duration)}
              </strong>
            </div>
            <input
              type="range"
              min={MIN_DURATION}
              max={MAX_DURATION}
              step={5}
              value={duration}
              aria-label={t("diagnostic.duration.label")}
              onChange={(event) => setDuration(Number(event.target.value))}
            />
            <p className="muted small">{t("diagnostic.duration.hint")}</p>
          </div>

          {state?.bypassCooldown && (
            <p className="diagnostic-debug">{t("diagnostic.bypass")}</p>
          )}

          <div className="diagnostic-actions">
            {state?.lastFile && (
              <Button
                variant="ghost"
                icon={FileText}
                type="button"
                busy={reportLoading}
                onClick={() => void loadReport(state.lastFile!)}
              >
                {t("diagnostic.report.viewLast")}
              </Button>
            )}
            <Button type="submit" icon={SquarePlay} disabled={!state?.canStart && !state?.bypassCooldown}>
              {t("diagnostic.start")}
            </Button>
          </div>
        </form>
      </Card>
    </>
  );
}

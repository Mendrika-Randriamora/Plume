import { useState } from "react";
import { useTranslation } from "react-i18next";
import {
  Button,
  CheckCircle2,
  FolderOpen,
  Square,
  SquarePlay,
  TriangleAlert,
  X,
} from "@/core/ui";
import { openDiagnosticsFolder } from "./api";
import { fileName, formatDuration } from "./format";
import type { DiagnosticController } from "./useDiagnostic";

const MIN_DURATION = 10;
const MAX_DURATION = 300;

interface Props {
  controller: DiagnosticController;
  onClose: () => void;
}

/** Choix de la durée, progression et résultat du relevé. */
export function DiagnosticDialog({ controller, onClose }: Props) {
  const { t } = useTranslation();
  const [duration, setDuration] = useState(60);
  const [openError, setOpenError] = useState<string | null>(null);

  const { state, progress, result, error, phase, cancelling, start, cancel, reset } = controller;
  const running = phase === "running" || Boolean(state?.running);

  const current = progress ?? {
    elapsedSecs: state?.runningElapsedSecs ?? 0,
    durationSecs: state?.runningDurationSecs ?? duration,
    sampleCount: 0,
  };
  const elapsed = Math.min(current.elapsedSecs, current.durationSecs);
  const remaining = Math.max(0, current.durationSecs - elapsed);
  const percent = current.durationSecs > 0 ? Math.min(100, (elapsed / current.durationSecs) * 100) : 0;

  const openFolder = async () => {
    if (!result) return;
    setOpenError(null);
    try {
      await openDiagnosticsFolder(result.directory);
    } catch (caught) {
      setOpenError(caught instanceof Error ? caught.message : t("diagnostic.done.openFailed"));
    }
  };

  const renderIdle = () => (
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
          <strong className="diagnostic-duration-value">{formatDuration(duration)}</strong>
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

      {state?.bypassCooldown && <p className="diagnostic-debug">{t("diagnostic.bypass")}</p>}
      {error && <p className="error small">{error}</p>}

      <div className="diagnostic-actions">
        <Button variant="ghost" type="button" onClick={onClose}>
          {t("common.cancel")}
        </Button>
        <Button type="submit" icon={SquarePlay}>
          {t("diagnostic.start")}
        </Button>
      </div>
    </form>
  );

  const renderProgress = () => (
    <div className="diagnostic-progress">
      <div className="diagnostic-progress-head">
        <strong>{t("diagnostic.progress.title")}</strong>
        <span className="muted small">
          {t("diagnostic.progress.samples", { count: current.sampleCount })}
        </span>
      </div>

      <div className="meter diagnostic-meter">
        <div style={{ width: `${percent}%` }} />
      </div>

      <div className="diagnostic-progress-head">
        <span>
          {t("diagnostic.progress.elapsed", {
            elapsed: formatDuration(elapsed),
            duration: formatDuration(current.durationSecs),
          })}
        </span>
        <span className="muted small">
          {t("diagnostic.progress.remaining", { remaining: formatDuration(remaining) })}
        </span>
      </div>

      <p className="muted small">{t("diagnostic.progress.keepOpen")}</p>

      <div className="diagnostic-actions">
        <Button variant="ghost" icon={Square} busy={cancelling} onClick={() => void cancel()}>
          {t("diagnostic.cancel")}
        </Button>
      </div>
    </div>
  );

  const renderFinished = () => (
    <div className="diagnostic-result">
      <div className="row gap">
        <CheckCircle2 size={20} strokeWidth={1.75} />
        <strong>{t("diagnostic.done.title")}</strong>
      </div>
      <p>{t("diagnostic.done.text")}</p>
      {result && (
        <div>
          <span className="detail-label">{t("diagnostic.done.file")}</span>
          <p className="diagnostic-file">{fileName(result.file)}</p>
        </div>
      )}
      {openError && <p className="error small">{openError}</p>}
      <div className="diagnostic-actions">
        <Button variant="ghost" onClick={onClose}>
          {t("common.close")}
        </Button>
        <Button icon={FolderOpen} onClick={() => void openFolder()}>
          {t("diagnostic.done.openFolder")}
        </Button>
      </div>
    </div>
  );

  const renderCancelled = () => (
    <div className="diagnostic-result">
      <div className="row gap">
        <TriangleAlert size={20} strokeWidth={1.75} />
        <strong>{t("diagnostic.cancelled.title")}</strong>
      </div>
      <p>{t("diagnostic.cancelled.text")}</p>
      <div className="diagnostic-actions">
        <Button onClick={onClose}>{t("common.close")}</Button>
      </div>
    </div>
  );

  const renderError = () => (
    <div className="diagnostic-result">
      <div className="row gap">
        <TriangleAlert size={20} strokeWidth={1.75} />
        <strong>{t("diagnostic.error.title")}</strong>
      </div>
      <p>{error ?? t("diagnostic.error.generic")}</p>
      <div className="diagnostic-actions">
        <Button variant="ghost" onClick={onClose}>
          {t("common.close")}
        </Button>
        {state?.canStart && (
          <Button icon={SquarePlay} onClick={reset}>
            {t("diagnostic.error.retry")}
          </Button>
        )}
      </div>
    </div>
  );

  return (
    <div className="modal-overlay" onClick={onClose}>
      <div
        className="modal diagnostic-modal"
        role="dialog"
        aria-modal="true"
        aria-labelledby="diagnostic-title"
        onClick={(event) => event.stopPropagation()}
      >
        <header className="modal-header">
          <div>
            <h2 id="diagnostic-title">{t("diagnostic.title")}</h2>
            <p className="muted small">{t("diagnostic.subtitle")}</p>
          </div>
          <Button
            variant="ghost"
            icon={X}
            onClick={onClose}
            aria-label={t("common.close")}
          />
        </header>

        <div className="modal-content">
          {running
            ? renderProgress()
            : phase === "finished"
              ? renderFinished()
              : phase === "cancelled"
                ? renderCancelled()
                : phase === "error"
                  ? renderError()
                  : renderIdle()}
        </div>
      </div>
    </div>
  );
}

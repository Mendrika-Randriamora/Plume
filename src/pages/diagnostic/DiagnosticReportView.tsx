import { useTranslation } from "react-i18next";
import i18n, { translate } from "@/core/i18n";
import { bytes, percentValue } from "@/core/format";
import {
  Button,
  Card,
  CheckCircle2,
  CircleAlert,
  FileText,
  FolderOpen,
  Info,
  Meter,
  SquarePlay,
  TriangleAlert,
} from "@/core/ui";
import type { AppIcon } from "@/core/ui";
import { fileName, formatDuration, formatMoment, formatRemaining } from "./format";
import type {
  DiagnosticApplication,
  DiagnosticFinding,
  DiagnosticMetric,
  DiagnosticReport,
  DiagnosticSeverity,
  DiagnosticStatus,
} from "./types";

const STATUS_ICONS: Record<DiagnosticStatus, AppIcon> = {
  good: CheckCircle2,
  watch: TriangleAlert,
  critical: CircleAlert,
};

const SEVERITY_ICONS: Record<DiagnosticSeverity, AppIcon> = {
  info: Info,
  warning: TriangleAlert,
  critical: CircleAlert,
};

const SEVERITY_ORDER: Record<DiagnosticSeverity, number> = {
  critical: 0,
  warning: 1,
  info: 2,
};

function meterTone(severity: DiagnosticSeverity): "warn" | "danger" | undefined {
  if (severity === "critical") return "danger";
  if (severity === "warning") return "warn";
  return undefined;
}

function formatUnit(value: number | undefined, unit: string | undefined): string {
  if (value === undefined) return "—";
  switch (unit) {
    case "percent":
      return percentValue(value, 0);
    case "celsius":
      return translate("common.celsius", {
        value: new Intl.NumberFormat(i18n.language, { maximumFractionDigits: 1 }).format(value),
      });
    case "bytes":
      return bytes(value);
    case "count":
    default:
      return new Intl.NumberFormat(i18n.language, { maximumFractionDigits: 0 }).format(value);
  }
}

function findingParams(finding: DiagnosticFinding) {
  return {
    value: formatUnit(finding.value, finding.unit),
    target: finding.target ?? "",
  };
}

/** Clés de conseils déduites des constats, sans doublon. */
function adviceKeys(report: DiagnosticReport): string[] {
  const ids = new Set(report.findings.map((finding) => finding.id));
  const keys: string[] = [];
  const add = (key: string) => {
    const full = `diagnostic.report.advice.${key}`;
    if (!keys.includes(full)) keys.push(full);
  };

  if (ids.has("ram_high") || ids.has("app_memory")) add("memory");
  if (ids.has("swap_high")) add("swap");
  if (ids.has("disk_high")) add("disk");
  if (ids.has("temperature_high")) add("temperature");
  if (ids.has("cpu_high") || ids.has("cpu_load") || ids.has("app_cpu")) add("cpu");
  if (ids.has("failed_units") || ids.has("journal_errors")) add("logs");

  add(keys.length === 0 ? "good" : "general");
  return keys;
}

interface Props {
  report: DiagnosticReport;
  canStart: boolean;
  cooldownRemainingSecs: number;
  openError: string | null;
  onNew: () => void;
  onOpenFile: () => void;
  onOpenFolder: () => void;
}

export function DiagnosticReportView({
  report,
  canStart,
  cooldownRemainingSecs,
  openError,
  onNew,
  onOpenFile,
  onOpenFolder,
}: Props) {
  const { t } = useTranslation();
  const StatusIcon = STATUS_ICONS[report.status];
  const actions = [...report.findings]
    .filter((finding) => finding.severity !== "info")
    .sort((left, right) => SEVERITY_ORDER[left.severity] - SEVERITY_ORDER[right.severity]);

  return (
    <>
      <section className={`diagnostic-banner ${report.status}`}>
        <div className="diagnostic-banner-main">
          <StatusIcon size={28} strokeWidth={1.75} />
          <div>
            <strong className="diagnostic-banner-title">
              {translate(`diagnostic.report.status.${report.status}.label`)}
            </strong>
            <p className="muted small">
              {translate(`diagnostic.report.status.${report.status}.hint`)}
            </p>
          </div>
        </div>
        <div className="diagnostic-score">
          <span>{t("diagnostic.report.score")}</span>
          <strong>{report.score}</strong>
        </div>
      </section>

      <Card title={t("diagnostic.report.actions.title")} hint={t("diagnostic.report.actions.hint")}>
        {actions.length === 0 ? (
          <div className="diagnostic-empty">
            <CheckCircle2 size={20} strokeWidth={1.75} />
            <p>{t("diagnostic.report.actions.empty")}</p>
          </div>
        ) : (
          <div className="diagnostic-findings">
            {actions.map((finding) => {
              const Icon = SEVERITY_ICONS[finding.severity];
              return (
                <article key={finding.id} className={`diagnostic-finding ${finding.severity}`}>
                  <div className="diagnostic-finding-head">
                    <Icon size={18} strokeWidth={1.75} />
                    <strong>{translate(`diagnostic.report.findings.${finding.id}.title`)}</strong>
                    <span className={`diagnostic-severity ${finding.severity}`}>
                      {translate(`diagnostic.report.severity.${finding.severity}`)}
                    </span>
                  </div>
                  <p>{translate(`diagnostic.report.findings.${finding.id}.detail`, findingParams(finding))}</p>
                  <p className="diagnostic-advice-line">
                    <strong>{t("diagnostic.report.actions.advice")}</strong>{" "}
                    {translate(`diagnostic.report.findings.${finding.id}.action`)}
                  </p>
                </article>
              );
            })}
          </div>
        )}
      </Card>

      <Card title={t("diagnostic.report.watch.title")} hint={t("diagnostic.report.watch.hint")}>
        <div className="diagnostic-metrics">
          {report.metrics.map((metric) => (
            <MetricCard key={metric.id} metric={metric} />
          ))}
        </div>
      </Card>

      <Card title={t("diagnostic.report.advice.title")}>
        <ul className="diagnostic-advice-list">
          {adviceKeys(report).map((key) => (
            <li key={key}>{translate(key)}</li>
          ))}
        </ul>
      </Card>

      <div className="grid-2">
        <ApplicationCard
          title={t("diagnostic.report.applications.cpu")}
          applications={report.topCpu}
          value={(application) => percentValue(application.cpuPercent, 0)}
          empty={t("diagnostic.report.applications.empty")}
        />
        <ApplicationCard
          title={t("diagnostic.report.applications.memory")}
          applications={report.topMemory}
          value={(application) => bytes(application.memoryBytes)}
          empty={t("diagnostic.report.applications.empty")}
        />
      </div>

      <Card
        title={t("diagnostic.report.file.title")}
        action={
          <div className="diagnostic-actions">
            <Button variant="ghost" icon={FolderOpen} onClick={onOpenFolder}>
              {t("diagnostic.done.openFolder")}
            </Button>
            <Button icon={FileText} onClick={onOpenFile}>
              {t("diagnostic.report.file.open")}
            </Button>
          </div>
        }
      >
        <div className="detail-grid">
          <div className="detail-item">
            <span className="detail-label">{t("diagnostic.report.file.name")}</span>
            <span className="detail-value diagnostic-file">{fileName(report.file)}</span>
          </div>
          <div className="detail-item">
            <span className="detail-label">{t("diagnostic.report.file.startedAt")}</span>
            <span className="detail-value">{formatMoment(report.startedAt)}</span>
          </div>
          <div className="detail-item">
            <span className="detail-label">{t("diagnostic.report.file.duration")}</span>
            <span className="detail-value">{formatDuration(report.durationSecs)}</span>
          </div>
          <div className="detail-item">
            <span className="detail-label">{t("diagnostic.report.file.samples")}</span>
            <span className="detail-value">{report.sampleCount}</span>
          </div>
        </div>
        {openError && <p className="error small">{openError}</p>}

        <div className="diagnostic-report-footer">
          {canStart ? (
            <Button icon={SquarePlay} onClick={onNew}>
              {t("diagnostic.report.new")}
            </Button>
          ) : (
            <p className="muted small">
              {t("diagnostic.report.next", {
                remaining: formatRemaining(cooldownRemainingSecs),
              })}
            </p>
          )}
        </div>
      </Card>
    </>
  );
}

function MetricCard({ metric }: { metric: DiagnosticMetric }) {
  const percent = metric.unit === "percent";

  return (
    <div className={`diagnostic-metric ${metric.severity}`}>
      <div className="diagnostic-metric-head">
        <span className="detail-label">{translate(`diagnostic.report.metrics.${metric.id}`)}</span>
        <span className={`diagnostic-severity ${metric.severity}`}>
          {translate(`diagnostic.report.severity.${metric.severity}`)}
        </span>
      </div>
      <strong className="diagnostic-metric-value">
        {formatUnit(metric.value, metric.unit)}
      </strong>
      {percent && <Meter value={metric.value} tone={meterTone(metric.severity)} />}
      {metric.target && <span className="muted small ellipsis">{metric.target}</span>}
    </div>
  );
}

function ApplicationCard({
  title,
  applications,
  value,
  empty,
}: {
  title: string;
  applications: DiagnosticApplication[];
  value: (application: DiagnosticApplication) => string;
  empty: string;
}) {
  const { t } = useTranslation();

  return (
    <Card title={title}>
      {applications.length === 0 ? (
        <p className="muted small">{empty}</p>
      ) : (
        <ul className="diagnostic-applications">
          {applications.map((application) => (
            <li key={application.name}>
              <span className="grow ellipsis">{application.name}</span>
              <span className="muted small">
                {t("diagnostic.report.applications.processes", {
                  count: application.processCount,
                })}
              </span>
              <strong>{value(application)}</strong>
            </li>
          ))}
        </ul>
      )}
    </Card>
  );
}

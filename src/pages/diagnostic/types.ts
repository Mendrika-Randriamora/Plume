export interface DiagnosticState {
  running: boolean;
  runningElapsedSecs: number | null;
  runningDurationSecs: number | null;
  lastCompletedAt: number | null;
  lastFile: string | null;
  cooldownSecs: number;
  cooldownRemainingSecs: number;
  bypassCooldown: boolean;
  canStart: boolean;
  diagnosticsDir: string;
}

export interface DiagnosticProgress {
  elapsedSecs: number;
  durationSecs: number;
  sampleCount: number;
}

export type DiagnosticSeverity = "info" | "warning" | "critical";
export type DiagnosticStatus = "good" | "watch" | "critical";

export interface DiagnosticMetric {
  id: string;
  value: number;
  unit: "percent" | "celsius" | "count";
  severity: DiagnosticSeverity;
  target?: string;
}

export interface DiagnosticFinding {
  id: string;
  severity: DiagnosticSeverity;
  value?: number;
  unit?: "percent" | "celsius" | "count" | "bytes";
  target?: string;
}

export interface DiagnosticApplication {
  name: string;
  processCount: number;
  cpuPercent: number;
  memoryBytes: number;
}

export interface DiagnosticReport {
  file: string;
  startedAt: number;
  finishedAt: number;
  durationSecs: number;
  sampleCount: number;
  score: number;
  status: DiagnosticStatus;
  metrics: DiagnosticMetric[];
  findings: DiagnosticFinding[];
  topCpu: DiagnosticApplication[];
  topMemory: DiagnosticApplication[];
}

export interface DiagnosticFinished {
  id: string;
  file: string;
  directory: string;
  finishedAt: number;
  sampleCount: number;
  report: DiagnosticReport;
}

export interface DiagnosticError {
  code: string;
}

export interface DiagnosticCancelled {
  elapsedSecs: number;
}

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

export interface DiagnosticFinished {
  id: string;
  file: string;
  directory: string;
  finishedAt: number;
  sampleCount: number;
}

export interface DiagnosticError {
  code: string;
}

export interface DiagnosticCancelled {
  elapsedSecs: number;
}

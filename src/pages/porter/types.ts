export type PortProtocol = "tcp" | "udp";

export interface PortEntry {
  port: number;
  protocol: PortProtocol;
  address: string;
  remote: string;
  state: string;
  listening: boolean;
  pid: number | null;
  process: string | null;
  /** Processus protégé : le port reste « occupé » mais n'est pas arrêtable. */
  system: boolean;
}

export type StopStatus =
  | "stopped"
  | "permissionDenied"
  | "protected"
  | "notFound"
  | "timeout"
  | "unsupported"
  | "elevationCancelled"
  | "elevationUnavailable"
  | "failed";

export interface StopOutcome {
  status: StopStatus;
}

export type PortStatus = "free" | "busy";

export interface WatchedPort {
  port: number;
  /** Étiquette libre ; null signifie « utiliser le nom du processus courant ». */
  label: string | null;
  /**
   * PID du processus auquel l'étiquette est rattachée. Elle n'est affichée que
   * tant que ce processus occupe le port, puis elle est effacée.
   */
  labelPid: number | null;
}

export interface PortOwner {
  pid: number;
  process: string | null;
}

export interface PorterConfig {
  watched: WatchedPort[];
  pinned: number[];
  includeOutgoing: boolean;
  filters: Record<PortStatus, boolean>;
}

export interface PortListRow {
  port: number;
  /** Entrée surveillée ; null pour un port simplement découvert par le scan. */
  watched: WatchedPort | null;
  entries: PortEntry[];
  status: PortStatus;
  representative: PortEntry | null;
  stoppable: PortEntry | null;
}

export interface StopTarget {
  pid: number;
  port: number;
  name: string;
}

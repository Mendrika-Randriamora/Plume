export type ApplicationSource =
  | "apt"
  | "dnf"
  | "pacman"
  | "yay"
  | "snap"
  | "flatpak"
  | "manuel"
  | "windows"
  | "store";

export interface Application {
  id: string;
  name: string;
  package_name: string;
  version: string | null;
  size: number | null;
  source: ApplicationSource;
  /** Absent sous Linux ; `false` quand aucune commande de désinstallation n'existe. */
  uninstall_available?: boolean;
}

export interface ApplicationDetails {
  name: string;
  package_name: string;
  version: string | null;
  size: number | null;
  source: ApplicationSource;
  desktop_file: string | null;
  desktop_content: string | null;
  description: string | null;
  icon: string | null;
  categories: string[] | null;
  exec: string | null;
  /** Métadonnées Windows : absentes (donc `undefined`) hors Windows. */
  publisher?: string;
  install_location?: string;
  display_icon_path?: string;
  install_date?: string;
  architecture?: string;
  registry_key?: string;
  uninstall_available?: boolean;
}

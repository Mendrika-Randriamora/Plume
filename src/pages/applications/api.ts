import { call } from "@/core/ipc";
import type {
  Application,
  ApplicationDetails,
  PackageManagerInfo,
  PackageOrigin,
  PackageSearchResult,
} from "./types";

/** Inventaire gardé en mémoire par Rust : rescanne seulement s'il est encore vide. */
export async function listApplications(): Promise<Application[]> {
  return await call<Application[]>("list_applications");
}

/** Rescanne les fichiers .desktop et remplace l'inventaire gardé en mémoire par Rust. */
export async function refreshApplications(): Promise<Application[]> {
  return await call<Application[]>("refresh_applications");
}

export async function searchApplications(query: string): Promise<Application[]> {
  return await call<Application[]>("search_applications", { query });
}

export async function getApplicationDetails(desktopId: string): Promise<ApplicationDetails> {
  return await call<ApplicationDetails>("get_application_details", { desktopId });
}

export async function uninstallApplication(desktopId: string): Promise<boolean> {
  return await call<boolean>("uninstall_application", { desktopId });
}

/** Lance l'application via son fichier `.desktop` (règles XDG / `gio launch`). */
export async function launchApplication(desktopId: string): Promise<void> {
  await call<void>("launch_application", { desktopId });
}

/** Gestionnaire détecté et présence de l'AUR (yay) sur les systèmes Arch. */
export async function getPackageManagerInfo(): Promise<PackageManagerInfo> {
  return await call<PackageManagerInfo>("package_manager_info");
}

/** Recherche en lecture seule dans les dépôts officiels et, si présent, l'AUR. */
export async function searchPackages(query: string): Promise<PackageSearchResult[]> {
  return await call<PackageSearchResult[]>("search_packages", { query });
}

export async function installPackage(name: string, origin: PackageOrigin): Promise<void> {
  await call<void>("install_package", { name, origin });
}

export async function updateAllPackages(): Promise<void> {
  await call<void>("update_all_packages");
}

/** Retourne les paquets supprimés ; un tableau vide signifie « rien à nettoyer ». */
export async function cleanPackages(): Promise<string[]> {
  return await call<string[]>("clean_packages");
}

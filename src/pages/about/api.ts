import { call } from "@/core/ipc";

/** Chemins réels utilisés par Plume pour ses fichiers locaux. */
export interface LocalPaths {
  configFile: string;
  backupsDir: string;
}

export const getLocalPaths = () => call<LocalPaths>("about_local_paths");
export const getThirdPartyLicenses = () => call<string>("about_third_party_licenses");

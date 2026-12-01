import { createContext, useContext, type ReactNode } from "react";
import {
  useDiagnosticController,
  type DiagnosticController,
} from "./useDiagnostic";

const DiagnosticContext = createContext<DiagnosticController | null>(null);

/**
 * Un seul contrôleur de diagnostic pour toute l'application : l'entrée de la
 * barre latérale et la page partagent ainsi le même relevé en cours.
 */
export function DiagnosticProvider({ children }: { children: ReactNode }) {
  const controller = useDiagnosticController();
  return (
    <DiagnosticContext.Provider value={controller}>
      {children}
    </DiagnosticContext.Provider>
  );
}

export function useDiagnostic(): DiagnosticController {
  const context = useContext(DiagnosticContext);
  if (!context) {
    throw new Error("useDiagnostic must be used within DiagnosticProvider");
  }
  return context;
}

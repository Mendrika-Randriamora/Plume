import { lazy } from "react";
import { Stethoscope } from "@/core/ui";

const DiagnosticPage = lazy(() =>
  import("./DiagnosticPage").then((m) => ({ default: m.DiagnosticPage })),
);

export const page = {
  id: "diagnostic",
  label: "diagnostic.title",
  icon: Stethoscope,
  component: DiagnosticPage,
  hiddenFromList: true,
} as const;

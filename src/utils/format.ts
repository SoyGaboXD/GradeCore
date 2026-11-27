import type { FeasibilityStatus } from "../types/api";

export function normalizeDecimalInput(raw: string): string {
  return raw.trim().replace(",", ".");
}

export function formatFeasibilityEs(status: FeasibilityStatus): {
  badge: string;
  detail: string;
  tone: "pass" | "risk" | "fail" | "neutral";
} {
  switch (status.kind) {
    case "AlreadyAchieved":
      return {
        badge: "Aprobado asegurado",
        detail: `Nota mínima garantizada: ${status.guaranteed_min}`,
        tone: "pass",
      };
    case "Feasible":
      return {
        badge: `Necesitas ${status.solution.required_score}`,
        detail: `Con ${status.solution.required_score} en pendientes obtienes ${status.solution.resulting_final_grade}.`,
        tone: "risk",
      };
    case "MathematicallyImpossible":
      return {
        badge: "Imposible aprobar",
        detail: status.max_possible
          ? `Máximo posible: ${status.max_possible}. ${status.reason}`
          : status.reason,
        tone: "fail",
      };
    case "Indeterminate":
      return {
        badge: "Indeterminado",
        detail: status.reason,
        tone: "neutral",
      };
    case "ComputationalLimitReached":
      return {
        badge: "Límite de búsqueda",
        detail: `Se evaluaron ${status.evaluated_points} puntos (límite ${status.limit}).`,
        tone: "neutral",
      };
  }
}

export function sumWeights(weights: string[]): number {
  return weights.reduce((acc, w) => {
    const n = Number.parseFloat(normalizeDecimalInput(w));
    return acc + (Number.isFinite(n) ? n : 0);
  }, 0);
}

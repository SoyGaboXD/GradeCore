import { describe, expect, it } from "vitest";
import {
  formatFeasibilityEs,
  normalizeDecimalInput,
  sumWeights,
} from "./format";

describe("format utilities", () => {
  it("normalizes Spanish decimal commas to dots", () => {
    expect(normalizeDecimalInput(" 14,75 ")).toBe("14.75");
    expect(normalizeDecimalInput("10.50")).toBe("10.50");
  });

  it("sums evaluation weights accurately", () => {
    expect(sumWeights(["25", "25", "25", "25"])).toBe(100);
    expect(sumWeights(["30", "30", "20"])).toBe(80);
  });

  it("formats FeasibilityStatus variants clearly in Spanish", () => {
    const feasible = formatFeasibilityEs({
      kind: "Feasible",
      solution: {
        required_score: "12.50",
        resulting_final_grade: "11",
        method: "ExactBinarySearch",
        explanation: "",
      },
    });
    expect(feasible.badge).toContain("12.50");
    expect(feasible.tone).toBe("risk");

    const imp = formatFeasibilityEs({
      kind: "MathematicallyImpossible",
      max_possible: "9",
      deficit: "2",
      reason: "Máximo insuficiente",
    });
    expect(imp.tone).toBe("fail");
  });
});

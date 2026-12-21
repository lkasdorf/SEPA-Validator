import { describe, expect, it } from "vitest";
import { en } from "./i18n/en";
import { de } from "./i18n/de";
import { statusLabel, type ValidationResult } from "./types";

const r = (status: ValidationResult["status"], errors: number, warnings: number): ValidationResult => ({
  file: "f.xml", path: "f.xml", namespace: "", schema: "", status, errors, warnings, messages: [],
});

describe("statusLabel", () => {
  it("uses singular and plural correctly", () => {
    expect(statusLabel(r("invalid", 1, 1), en)).toBe("INVALID (1 error, 1 warning)");
    expect(statusLabel(r("invalid", 3, 0), en)).toBe("INVALID (3 errors)");
    expect(statusLabel(r("warnings", 0, 2), en)).toBe("WARNINGS (2)");
  });

  it("is written in German too", () => {
    expect(statusLabel(r("invalid", 1, 1), de)).toBe("UNGÜLTIG (1 Fehler, 1 Warnung)");
    expect(statusLabel(r("invalid", 2, 3), de)).toBe("UNGÜLTIG (2 Fehler, 3 Warnungen)");
    expect(statusLabel(r("no_schema", 0, 1), de)).toBe("KEIN SCHEMA");
  });
});

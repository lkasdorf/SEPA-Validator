import { describe, expect, it } from "vitest";
import { en } from "./i18n/en";
import { de } from "./i18n/de";
import { canGenerate, isPaymentFile, normalizeOpening, previewLine, statementSchemaMissing } from "./statementGen";
import type { SchemaInfo, StatementPreview } from "./types";

describe("isPaymentFile", () => {
  it("accepts pain.001 and pain.008, including the Swiss variants", () => {
    expect(isPaymentFile("urn:iso:std:iso:20022:tech:xsd:pain.001.001.09")).toBe(true);
    expect(isPaymentFile("urn:iso:std:iso:20022:tech:xsd:pain.008.001.02")).toBe(true);
    expect(isPaymentFile("http://www.six-interbank-clearing.com/de/pain.001.001.09.ch.03.xsd")).toBe(true);
  });

  it("rejects statements, status reports and unknown files", () => {
    expect(isPaymentFile("urn:iso:std:iso:20022:tech:xsd:camt.053.001.08")).toBe(false);
    expect(isPaymentFile("urn:iso:std:iso:20022:tech:xsd:pain.002.001.10")).toBe(false);
    expect(isPaymentFile("")).toBe(false);
  });
});

describe("normalizeOpening", () => {
  it("accepts plain and thousands-separated amounts", () => {
    expect(normalizeOpening("10000.00")).toBe("10000.00");
    expect(normalizeOpening("10,000.00")).toBe("10000.00");
    expect(normalizeOpening("-250.5")).toBe("-250.50");
    expect(normalizeOpening(" 42 ")).toBe("42.00");
  });

  it("refuses German decimal commas, three decimals and text", () => {
    for (const bad of ["10.000,00", "12,50", "1.234", "abc", "", "-"]) {
      expect(normalizeOpening(bad), bad).toBeNull();
    }
  });
});

const preview = (p: Partial<StatementPreview>): StatementPreview => ({
  accounts: 1,
  days: 1,
  statements: 1,
  transactions: 1,
  problems: [],
  ...p,
});

describe("statementSchemaMissing", () => {
  const row = (filename: string, present: boolean): SchemaInfo => ({
    namespace: `urn:iso:std:iso:20022:tech:xsd:${filename.replace(/\.xsd$/, "")}`,
    filename,
    present,
  });

  it("is true when camt.053.001.08.xsd is listed but not imported", () => {
    expect(statementSchemaMissing([row("pain.001.001.09.xsd", true), row("camt.053.001.08.xsd", false)])).toBe(true);
  });

  it("is false when it is imported, or when the status is unknown", () => {
    expect(statementSchemaMissing([row("camt.053.001.08.xsd", true)])).toBe(false);
    expect(statementSchemaMissing([])).toBe(false);
  });
});

describe("canGenerate", () => {
  const ready = { preview: preview({}), opening: "10000.00", busy: false, validating: false };

  it("allows generating a bookable file with a valid opening balance", () => {
    expect(canGenerate(ready)).toBe(true);
  });

  it("waits while a validation run is active, so appending can't cut it short", () => {
    expect(canGenerate({ ...ready, validating: true })).toBe(false);
  });

  it("refuses without a preview, with problems, while busy or with a bad amount", () => {
    expect(canGenerate({ ...ready, preview: null })).toBe(false);
    expect(canGenerate({ ...ready, preview: preview({ problems: ["x"] }) })).toBe(false);
    expect(canGenerate({ ...ready, busy: true })).toBe(false);
    expect(canGenerate({ ...ready, opening: null })).toBe(false);
  });
});

describe("previewLine", () => {
  it("counts booking days and transactions", () => {
    expect(previewLine(preview({ days: 3, statements: 3, transactions: 14 }), en)).toBe("3 booking days, 14 transactions");
    expect(previewLine(preview({}), en)).toBe("1 booking day, 1 transaction");
  });

  it("names the statements and accounts when there are several accounts", () => {
    expect(previewLine(preview({ accounts: 2, days: 3, statements: 4, transactions: 7 }), en)).toBe(
      "4 statements for 2 accounts over 3 booking days, 7 transactions"
    );
  });

  it("is written in German too", () => {
    expect(previewLine(preview({}), de)).toBe("1 Buchungstag, 1 Transaktion");
    expect(previewLine(preview({ accounts: 2, days: 3, statements: 4, transactions: 7 }), de)).toBe(
      "4 Auszüge für 2 Konten über 3 Buchungstage, 7 Transaktionen"
    );
  });
});

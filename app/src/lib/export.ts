import { get } from "svelte/store";
import { save } from "@tauri-apps/plugin-dialog";
import { writeTextFile } from "./api";
import { t, type Messages } from "./i18n";
import type { ValidationResult, RemittanceEntry } from "./types";
import { statusLabel } from "./types";
import { transactionsCsv } from "./transactionsCsv";

function stamp(): string {
  const d = new Date();
  const p = (n: number) => String(n).padStart(2, "0");
  return `${d.getFullYear()}${p(d.getMonth() + 1)}${p(d.getDate())}_${p(d.getHours())}${p(d.getMinutes())}${p(d.getSeconds())}`;
}

export async function exportTxt(results: ValidationResult[]): Promise<void> {
  const path = await save({ defaultPath: `SEPA_Validation_${stamp()}.txt`, filters: [{ name: "Text", extensions: ["txt"] }] });
  if (!path) return;
  await writeTextFile(path, validationReport(results, new Date().toISOString(), get(t)));
}

/** The TXT report of a run, in the interface language. `created` is its timestamp. */
export function validationReport(results: ValidationResult[], created: string, m: Messages): string {
  const w = m.report;
  const ok = results.filter((r) => r.status === "ok").length;
  let out = `${w.title} - ${created}\n${w.totals(results.length, ok, results.length - ok)}\n${"=".repeat(80)}\n`;
  for (const r of results) {
    out += `\n${w.file}: ${r.path}\n${w.namespace}: ${r.namespace}\n${w.schema}: ${r.schema}\n${w.status}: ${statusLabel(r, m)}\n`;
    r.messages.forEach((msg, i) => {
      const loc = msg.line ? ` (${w.line} ${msg.line}${msg.column ? `, ${w.column} ${msg.column}` : ""})` : "";
      out += `[${i + 1}] ${msg.severity === "error" ? w.error : w.warning}: ${msg.text}${loc}\n`;
      if (msg.hint) out += `    ${w.hint}: ${msg.hint}\n`;
    });
    out += `${"-".repeat(80)}\n`;
  }
  return out;
}

export async function exportCsv(results: ValidationResult[]): Promise<void> {
  const path = await save({ defaultPath: `SEPA_Validation_${stamp()}.csv`, filters: [{ name: "CSV", extensions: ["csv"] }] });
  if (!path) return;
  const esc = (s: string) => `"${s.replace(/"/g, '""')}"`;
  let out = "file;namespace;schema;status;errors;warnings\n";
  for (const r of results) {
    out += [esc(r.file), esc(r.namespace), esc(r.schema), esc(statusLabel(r, get(t))), r.errors, r.warnings].join(";") + "\n";
  }
  await writeTextFile(path, out);
}

export async function exportRemittanceCsv(
  transactions: RemittanceEntry[],
  sourceFile: string
): Promise<void> {
  const base = sourceFile.replace(/\.[^.]+$/, "") || "file";
  const path = await save({
    defaultPath: `Remittance_${base}_${stamp()}.csv`,
    filters: [{ name: "CSV", extensions: ["csv"] }],
  });
  if (!path) return;
  const esc = (s: string) => `"${s.replace(/"/g, '""')}"`;
  const m = get(t);
  let out = `#;${m.remittance.origin};${m.common.remittanceInfo}\n`;
  transactions.forEach((t, i) => {
    const origin = t.instrId ?? t.endToEndId ?? "";
    const remittance = (t.ustrd ?? "").replace(/\r?\n/g, " ");
    out += [i + 1, esc(origin), esc(remittance)].join(";") + "\n";
  });
  await writeTextFile(path, out);
}

export async function exportTransactionsCsv(
  transactions: RemittanceEntry[],
  directDebit: boolean,
  sourceFile: string,
  numbers?: number[]
): Promise<void> {
  const base = sourceFile.replace(/\.[^.]+$/, "") || "file";
  const path = await save({
    defaultPath: `Transactions_${base}_${stamp()}.csv`,
    filters: [{ name: "CSV", extensions: ["csv"] }],
  });
  if (!path) return;
  await writeTextFile(path, transactionsCsv(transactions, directDebit, get(t), numbers));
}

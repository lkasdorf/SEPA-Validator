import type { Messages } from "./i18n";

// Plain-language names for camt statement codes shown in the Overview.

/** `map[key]` for own keys only: codes come from the file, so "constructor" must not match. */
function lookup(map: Record<string, string>, key: string): string | undefined {
  return Object.hasOwn(map, key) ? map[key] : undefined;
}

export function kindLabel(kind: string, m: Messages): string {
  return lookup(m.summary.kinds, kind) ?? kind;
}

export function balanceLabel(code: string | null, m: Messages): string {
  return code ? (lookup(m.summary.balances, code) ?? code) : "";
}

/** Label of a statement entry detail as the backend names it ("Value date"). */
export function detailLabel(label: string, m: Messages): string {
  return lookup(m.detailLabels, label) ?? label;
}

/** Value of a statement entry detail: words like "yes" are translated, data is not. */
export function detailValue(label: string, value: string, m: Messages): string {
  return label === "Reversal" ? (lookup(m.detailValues, value) ?? value) : value;
}

import { writable } from "svelte/store";

/** Groups of DK usage rules; the ids match `rules::Group` in the backend. */
export type RuleGroup =
  | "characters"
  | "references"
  | "payment-type"
  | "creditor"
  | "amounts-names"
  | "addresses-remittance"
  | "accounts-parties";

/** The groups in the order the settings list them. Their names and
 *  descriptions are in the interface texts (`settings.groups`). */
export const RULE_GROUPS: { id: RuleGroup }[] = [
  { id: "characters" },
  { id: "references" },
  { id: "payment-type" },
  { id: "creditor" },
  { id: "amounts-names" },
  { id: "addresses-remittance" },
  { id: "accounts-parties" },
];

const KEY = "sepa-validator.disabledRules";
const IDS = new Set<string>(RULE_GROUPS.map((g) => g.id));

/** The stored list of switched-off groups. Unknown or broken values count as
 *  "all on", so new groups are on by default. */
export function parseDisabled(raw: string | null): RuleGroup[] {
  if (!raw) return [];
  try {
    const v: unknown = JSON.parse(raw);
    if (!Array.isArray(v)) return [];
    return [...new Set(v.filter((x): x is RuleGroup => typeof x === "string" && IDS.has(x)))];
  } catch {
    return [];
  }
}

function storage(): Storage | null {
  try {
    return globalThis.localStorage ?? null;
  } catch {
    return null;
  }
}

/** DK rule groups switched off in the settings (all on by default). */
export const disabledRules = writable<RuleGroup[]>(parseDisabled(storage()?.getItem(KEY) ?? null));

disabledRules.subscribe((groups) => {
  try {
    storage()?.setItem(KEY, JSON.stringify(groups));
  } catch {
    /* storage unavailable: the setting lasts for this session */
  }
});

/** Switch one group on or off. */
export function setRuleGroup(id: RuleGroup, enabled: boolean): void {
  disabledRules.update((d) => (enabled ? d.filter((x) => x !== id) : d.includes(id) ? d : [...d, id]));
}

export const settingsDialogOpen = writable<boolean>(false);

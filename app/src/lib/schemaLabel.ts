import type { Messages } from "./i18n";

/** Plain-language name for the XSD a file was validated against, so the log can
 *  say which kind of payment the app took the file for (several DK subsets share
 *  one namespace, e.g. SEPA, urgent euro and foreign pain.001.001.09). */
export function schemaLabel(schema: string, m: Messages): string | undefined {
  return Object.hasOwn(m.schemas, schema) ? m.schemas[schema] : undefined;
}

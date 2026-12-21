import { signedAmount, type RemittanceEntry } from "./types";
import type { Messages } from "./i18n";

const esc = (s: string) => `"${s.replace(/"/g, '""')}"`;

/** CSV of the Transactions table for Excel in a German locale: `;`-separated,
 *  decimal comma in amounts, UTF-8 BOM so umlauts in names survive. Mandate
 *  columns only for direct debits. `numbers` are the `#` values (the position
 *  in the file, which a filtered list keeps); default 1..n. Statement entries
 *  (camt) get booking date, GVC, GVC text and ISO code columns and debits a
 *  minus sign. The column headers are in the interface language `m`. */
export function transactionsCsv(
  transactions: RemittanceEntry[],
  directDebit: boolean,
  m: Messages,
  numbers?: number[]
): string {
  const w = m.common;
  const statement = transactions.some((t) => t.creditDebit != null);
  const header = [
    "#",
    ...(statement ? [w.bookingDate] : []),
    w.name, "IBAN", w.amount, w.currency,
    ...(statement ? ["GVC", w.gvcText, w.isoCode] : []),
    w.remittanceInfo,
  ];
  if (directDebit) header.push(w.mandateId, w.signatureDate);
  let out = "﻿" + header.join(";") + "\n";
  transactions.forEach((t, i) => {
    const cells: (string | number)[] = [
      numbers?.[i] ?? i + 1,
      ...(statement ? [esc(t.bookingDate ?? "")] : []),
      esc(t.name ?? ""),
      esc(t.iban ?? ""),
      esc((signedAmount(t) ?? "").replace(".", ",")),
      esc(t.currency ?? ""),
      ...(statement ? [esc(t.gvc ?? ""), esc(t.gvcText ?? ""), esc(t.isoTxCode ?? "")] : []),
      esc((t.ustrd ?? "").replace(/\r?\n/g, " ")),
    ];
    if (directDebit) cells.push(esc(t.mandateId ?? ""), esc(t.signatureDate ?? ""));
    out += cells.join(";") + "\n";
  });
  return out;
}

//! Plausibility checks the XSD can't express, reported as warnings with the
//! line in the formatted text: control values (NbOfTxs/CtrlSum) against the
//! actual transactions, IBAN check digits, past execution dates, duplicate
//! EndToEndIds and mandate signature dates after the collection date, in the
//! future or implausibly old (before 1960). `check` also runs the statement checks (`statements`) and the DK
//! usage rules (`rules`, reported as errors).

use std::collections::HashMap;

use quick_xml::events::Event;
use quick_xml::reader::Reader;

use crate::i18n::{t, tr};
use crate::model::{Message, Severity};

/// Run all checks on a (formatted) document. `today` is `YYYY-MM-DD`.
#[cfg(test)]
pub fn check(xml: &str, today: &str) -> Vec<Message> {
    check_without(xml, today, &[])
}

/// Like `check`, but without the DK rules in the `disabled` groups.
pub fn check_without(xml: &str, today: &str, disabled: &[crate::rules::Group]) -> Vec<Message> {
    let mut c = Checker {
        today,
        ..Checker::default()
    };
    let mut reader = Reader::from_str(xml);
    let mut lines = LineCounter::new(xml);
    let mut stack: Vec<String> = Vec::new();
    loop {
        let line = lines.at(reader.buffer_position() as usize);
        match reader.read_event() {
            Ok(Event::Start(e)) => {
                let name = String::from_utf8_lossy(e.local_name().as_ref()).into_owned();
                c.start(&name, &stack, line);
                stack.push(name);
            }
            Ok(Event::Empty(e)) => {
                let name = String::from_utf8_lossy(e.local_name().as_ref()).into_owned();
                c.start(&name, &stack, line);
            }
            Ok(Event::End(_)) => {
                if let Some(name) = stack.pop() {
                    c.end(&name);
                }
            }
            Ok(Event::Text(t)) => {
                if let Ok(v) = t.unescape() {
                    c.text(&stack, &v, line);
                }
            }
            Ok(Event::CData(t)) => c.text(&stack, &String::from_utf8_lossy(&t), line),
            Ok(Event::Eof) | Err(_) => break,
            Ok(_) => {}
        }
    }
    let mut out = c.finish();
    out.extend(crate::statements::check(xml));
    out.extend(crate::rules::check_without(xml, disabled));
    out.sort_by_key(|m| m.line);
    out
}

/// Today's date (UTC) as `YYYY-MM-DD`.
pub fn today() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let (y, m, d) = civil_from_days((secs / 86_400) as i64);
    format!("{y:04}-{m:02}-{d:02}")
}

/// Days since 1970-01-01 to a calendar date (Howard Hinnant's algorithm).
pub(crate) fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let y = yoe + era * 400 + i64::from(m <= 2);
    (y, m, d)
}

/// IBAN check digits (ISO 13616, mod 97).
pub fn iban_is_valid(iban: &str) -> bool {
    let iban = iban.trim();
    if iban.len() < 5 || !iban.chars().all(|c| c.is_ascii_alphanumeric()) {
        return false;
    }
    let rearranged = iban[4..].chars().chain(iban[..4].chars());
    let mut rem = 0u32;
    for c in rearranged {
        let v = c.to_digit(36).unwrap_or(0);
        rem = if v >= 10 {
            (rem * 100 + v) % 97
        } else {
            (rem * 10 + v) % 97
        };
    }
    rem == 1
}

/// Fixed-point amount with 5 decimals, the most ISO 20022 amounts allow.
/// Parsed amounts are never negative; sums of debits and credits can be.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Amount(pub(crate) i128);

impl Amount {
    pub(crate) fn parse(s: &str) -> Option<Self> {
        let s = s.trim();
        let (int, frac) = s.split_once('.').unwrap_or((s, ""));
        let digits = |p: &str| p.bytes().all(|b| b.is_ascii_digit());
        if int.is_empty() || int.len() > 25 || frac.len() > 5 || !digits(int) || !digits(frac) {
            return None;
        }
        format!("{int}{frac:0<5}").parse().ok().map(Amount)
    }

    /// Signed: `-` in front of negative amounts (-30.50).
    pub(crate) fn display_signed(self) -> String {
        if self.0 < 0 {
            format!("-{}", Amount(-self.0).display())
        } else {
            self.display()
        }
    }

    /// At least two decimals, trailing zeros beyond that dropped (30.50, 0.125).
    pub(crate) fn display(self) -> String {
        let s = format!("{}.{:05}", self.0 / 100_000, self.0 % 100_000);
        let keep = s.len() - 3; // "x.yy": always keep two decimals
        let significant = s.trim_end_matches('0').len();
        s[..significant.max(keep)].to_string()
    }
}

/// Declared control values and the actual transactions of the file or a PmtInf.
#[derive(Default)]
struct Totals {
    nb_of_txs: Option<(String, u32)>,
    ctrl_sum: Option<(String, u32)>,
    count: u64,
    sum: Amount,
    sum_known: bool,
}

impl Totals {
    fn new() -> Self {
        Totals {
            sum_known: true,
            ..Totals::default()
        }
    }

    fn add(&mut self, amount: Option<Amount>) {
        self.count += 1;
        match amount {
            Some(a) => self.sum = Amount(self.sum.0 + a.0),
            None => self.sum_known = false,
        }
    }

    fn compare(&self, scope: &str, out: &mut Vec<Message>) {
        let hint = t(
            "Banks usually reject a file whose control values don't match its transactions.",
            "Banken lehnen Dateien meist ab, deren Kontrollwerte nicht zu den Transaktionen passen.",
        );
        let (contains, add_up) = if scope == "GrpHdr" {
            (
                t("the file contains", "die Datei enthält"),
                t(
                    "the transaction amounts add up to",
                    "die Beträge der Transaktionen ergeben",
                ),
            )
        } else {
            (
                t(
                    "this payment block contains",
                    "dieser Zahlungsblock enthält",
                ),
                t(
                    "the amounts in this payment block add up to",
                    "die Beträge in diesem Zahlungsblock ergeben",
                ),
            )
        };
        if let Some((declared, line)) = &self.nb_of_txs {
            if declared.trim().parse::<u64>().ok() != Some(self.count) {
                let txs = if self.count == 1 {
                    t("transaction", "Transaktion")
                } else {
                    t("transactions", "Transaktionen")
                };
                out.push(warning(
                    tr!(
                        "{scope}/NbOfTxs is {declared}, but {contains} {} {txs}.",
                        "{scope}/NbOfTxs ist {declared}, aber {contains} {} {txs}.",
                        self.count
                    ),
                    *line,
                    hint,
                ));
            }
        }
        if let Some((declared, line)) = &self.ctrl_sum {
            if self.sum_known && Amount::parse(declared).is_some_and(|d| d != self.sum) {
                out.push(warning(
                    tr!(
                        "{scope}/CtrlSum is {declared}, but {add_up} {}.",
                        "{scope}/CtrlSum ist {declared}, aber {add_up} {}.",
                        self.sum.display()
                    ),
                    *line,
                    hint,
                ));
            }
        }
    }
}

#[derive(Clone, Copy, Default, PartialEq)]
enum Kind {
    #[default]
    Other,
    CreditTransfer,
    DirectDebit,
}

#[derive(Default)]
struct Checker<'a> {
    today: &'a str,
    kind: Kind,
    file: Option<Totals>,
    block: Option<Totals>,
    pending_amount: Option<Option<Amount>>,
    end_to_end: HashMap<String, u32>,
    /// The collection date of the current PmtInf (pain.008).
    collection: Option<String>,
    out: Vec<Message>,
}

impl Checker<'_> {
    fn tx_element(&self) -> &'static str {
        match self.kind {
            Kind::CreditTransfer => "CdtTrfTxInf",
            Kind::DirectDebit => "DrctDbtTxInf",
            Kind::Other => "",
        }
    }

    fn start(&mut self, name: &str, stack: &[String], _line: u32) {
        if stack.len() == 1 {
            self.kind = match name {
                "CstmrCdtTrfInitn" => Kind::CreditTransfer,
                "CstmrDrctDbtInitn" => Kind::DirectDebit,
                _ => Kind::Other,
            };
            if self.kind != Kind::Other {
                self.file = Some(Totals::new());
            }
        }
        if self.kind == Kind::Other {
            return;
        }
        if name == "PmtInf" {
            self.block = Some(Totals::new());
            self.collection = None;
        } else if name == self.tx_element() {
            self.pending_amount = Some(None);
        }
    }

    fn end(&mut self, name: &str) {
        if self.kind == Kind::Other {
            return;
        }
        if name == self.tx_element() {
            let amount = self.pending_amount.take().flatten();
            for totals in [&mut self.file, &mut self.block].into_iter().flatten() {
                totals.add(amount);
            }
        } else if name == "PmtInf" {
            if let Some(block) = self.block.take() {
                block.compare("PmtInf", &mut self.out);
            }
        }
    }

    fn text(&mut self, stack: &[String], value: &str, line: u32) {
        let [.., parent, element] = stack else { return };
        let (parent, element) = (parent.as_str(), element.as_str());
        if element == "IBAN" && !iban_is_valid(value) {
            self.out.push(warning(
                t(
                    "IBAN check digits are wrong (mod-97 check failed); probably a typo.",
                    "Die IBAN-Prüfziffern sind falsch (Mod-97-Prüfung fehlgeschlagen); vermutlich ein Tippfehler.",
                )
                .into(),
                line,
                t(
                    "Compare the IBAN with the account holder's details.",
                    "Die IBAN mit den Angaben des Kontoinhabers vergleichen.",
                ),
            ));
        }
        if self.kind == Kind::Other {
            return;
        }
        match (parent, element) {
            ("GrpHdr", "NbOfTxs") => {
                set(&mut self.file, |t| t.nb_of_txs = Some((value.into(), line)))
            }
            ("GrpHdr", "CtrlSum") => {
                set(&mut self.file, |t| t.ctrl_sum = Some((value.into(), line)))
            }
            ("PmtInf", "NbOfTxs") => set(&mut self.block, |t| {
                t.nb_of_txs = Some((value.into(), line))
            }),
            ("PmtInf", "CtrlSum") => {
                set(&mut self.block, |t| t.ctrl_sum = Some((value.into(), line)))
            }
            (_, "InstdAmt") if self.pending_amount.is_some() => {
                self.pending_amount = Some(Amount::parse(value));
            }
            ("PmtId", "EndToEndId") => self.end_to_end_id(value.trim(), line),
            ("PmtInf", "ReqdExctnDt") | ("ReqdExctnDt", "Dt" | "DtTm") => {
                self.date(Requested::Execution, value, line);
            }
            ("PmtInf", "ReqdColltnDt") => {
                self.collection = iso_date(value).map(str::to_string);
                self.date(Requested::Collection, value, line);
            }
            ("MndtRltdInf", "DtOfSgntr") => self.signature_date(value, line),
            _ => {}
        }
    }

    fn end_to_end_id(&mut self, id: &str, line: u32) {
        if id.is_empty() || id == "NOTPROVIDED" {
            return;
        }
        if let Some(first) = self.end_to_end.get(id) {
            let text = tr!(
                "EndToEndId '{id}' is used more than once (first on line {first}).",
                "EndToEndId '{id}' kommt mehrfach vor (zuerst in Zeile {first})."
            );
            self.out.push(warning(
                text,
                line,
                t(
                    "EndToEndIds should be unique so each payment can be traced.",
                    "EndToEndIds sollten eindeutig sein, damit sich jede Zahlung nachverfolgen lässt.",
                ),
            ));
        } else {
            self.end_to_end.insert(id.to_string(), line);
        }
    }

    /// A mandate can't be signed after the direct debit is collected, in the
    /// future, or before direct debits existed: the date is probably a typo.
    fn signature_date(&mut self, value: &str, line: u32) {
        let before_collection = t(
            "DtOfSgntr is the day the debtor signed the mandate, so it lies before the \
             collection. Check the date against the mandate.",
            "DtOfSgntr ist der Tag, an dem der Zahler das Mandat unterschrieben hat, und liegt \
             deshalb vor dem Einzug. Das Datum mit dem Mandat abgleichen.",
        );
        let Some(date) = iso_date(value) else { return };
        // Each wrong date gets its own warning with its line: they are typos
        // to fix one by one, so a tally would hide where they are.
        let (text, hint) = match self.collection.as_deref() {
            _ if date > self.today => (
                tr!(
                    "Mandate signature date {date} is in the future.",
                    "Das Unterschriftsdatum des Mandats {date} liegt in der Zukunft."
                ),
                before_collection,
            ),
            _ if date < OLDEST_MANDATE => (
                tr!(
                    "Mandate signature date {date} is implausibly old.",
                    "Das Unterschriftsdatum des Mandats {date} ist unplausibel alt."
                ),
                t(
                    "Direct debit mandates did not exist before the 1960s, so the year is \
                     probably a typo (e.g. 0226 for 2026). Check the date against the mandate.",
                    "Lastschriftmandate gab es vor den 1960er-Jahren nicht, das Jahr ist also \
                     vermutlich ein Tippfehler (z. B. 0226 statt 2026). Das Datum mit dem Mandat \
                     abgleichen.",
                ),
            ),
            Some(collection) if date > collection => (
                tr!(
                    "Mandate signature date {date} is after the collection date {collection}.",
                    "Das Unterschriftsdatum des Mandats {date} liegt nach dem Einzugsdatum {collection}."
                ),
                before_collection,
            ),
            _ => return,
        };
        self.out.push(warning(text, line, hint));
    }

    fn date(&mut self, what: Requested, value: &str, line: u32) {
        let date = iso_date(value).unwrap_or("");
        let well_formed = !date.is_empty();
        // 1999-01-01 is the German DK convention for "execute as soon as possible".
        if well_formed && date != "1999-01-01" && date < self.today {
            let text = match what {
                Requested::Execution => tr!(
                    "Requested execution date {date} is in the past.",
                    "Das gewünschte Ausführungsdatum {date} liegt in der Vergangenheit."
                ),
                Requested::Collection => tr!(
                    "Requested collection date {date} is in the past.",
                    "Das gewünschte Einzugsdatum {date} liegt in der Vergangenheit."
                ),
            };
            self.out.push(warning(
                text,
                line,
                t(
                    "Banks reject past dates or move them to the next business day; check before uploading.",
                    "Banken lehnen Daten in der Vergangenheit ab oder verschieben sie auf den nächsten Geschäftstag; vor dem Einreichen prüfen.",
                ),
            ));
        }
    }

    fn finish(mut self) -> Vec<Message> {
        if let Some(file) = self.file.take() {
            file.compare("GrpHdr", &mut self.out);
        }
        self.out
    }
}

/// The requested date of a payment block: execution (pain.001) or collection (pain.008).
#[derive(Clone, Copy)]
enum Requested {
    Execution,
    Collection,
}

/// Signature dates before this are typos: direct debits (the German
/// Lastschriftabkommen, the UK Direct Debit) only started in the mid-1960s, and
/// migrated pre-SEPA mandates keep their original date, so it can't be later.
const OLDEST_MANDATE: &str = "1960-01-01";

/// The `YYYY-MM-DD` at the start of a date or date-time, if it has that form.
fn iso_date(value: &str) -> Option<&str> {
    let date = value.trim().get(..10)?;
    date.bytes()
        .enumerate()
        .all(|(i, b)| {
            if i == 4 || i == 7 {
                b == b'-'
            } else {
                b.is_ascii_digit()
            }
        })
        .then_some(date)
}

fn set(totals: &mut Option<Totals>, f: impl FnOnce(&mut Totals)) {
    if let Some(t) = totals.as_mut() {
        f(t);
    }
}

pub(crate) fn warning(text: String, line: u32, hint: &str) -> Message {
    Message {
        severity: Severity::Warning,
        text,
        line: Some(line),
        column: None,
        hint: Some(hint.to_string()),
    }
}

/// Maps byte offsets to 1-based line numbers for offsets visited in order.
pub(crate) struct LineCounter<'a> {
    bytes: &'a [u8],
    pos: usize,
    line: u32,
}

impl<'a> LineCounter<'a> {
    pub(crate) fn new(text: &'a str) -> Self {
        LineCounter {
            bytes: text.as_bytes(),
            pos: 0,
            line: 1,
        }
    }

    pub(crate) fn at(&mut self, pos: usize) -> u32 {
        let pos = pos.min(self.bytes.len());
        if pos > self.pos {
            self.line += self.bytes[self.pos..pos]
                .iter()
                .filter(|&&b| b == b'\n')
                .count() as u32;
            self.pos = pos;
        }
        self.line
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Severity;

    const TODAY: &str = "2026-10-09";

    /// One credit transfer: (EndToEndId, amount, creditor IBAN).
    type Tx<'a> = (&'a str, &'a str, &'a str);

    /// A formatted pain.001.001.09 file, one element per line (like the viewer).
    fn pain001(grp: (&str, &str), pmt: (&str, &str), date: &str, txs: &[Tx]) -> String {
        let mut x = String::from(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<Document xmlns=\"urn:iso:std:iso:20022:tech:xsd:pain.001.001.09\">\n  <CstmrCdtTrfInitn>\n    <GrpHdr>\n      <MsgId>M1</MsgId>\n",
        );
        x += &format!(
            "      <NbOfTxs>{}</NbOfTxs>\n      <CtrlSum>{}</CtrlSum>\n    </GrpHdr>\n",
            grp.0, grp.1
        );
        x += "    <PmtInf>\n      <PmtInfId>P1</PmtInfId>\n";
        x += &format!(
            "      <NbOfTxs>{}</NbOfTxs>\n      <CtrlSum>{}</CtrlSum>\n",
            pmt.0, pmt.1
        );
        x += &format!("      <ReqdExctnDt>\n        <Dt>{date}</Dt>\n      </ReqdExctnDt>\n");
        x += "      <DbtrAcct>\n        <Id>\n          <IBAN>DE89370400440532013000</IBAN>\n        </Id>\n      </DbtrAcct>\n";
        for (e2e, amt, iban) in txs {
            x += &format!(
                "      <CdtTrfTxInf>\n        <PmtId>\n          <EndToEndId>{e2e}</EndToEndId>\n        </PmtId>\n        <Amt>\n          <InstdAmt Ccy=\"EUR\">{amt}</InstdAmt>\n        </Amt>\n        <CdtrAcct>\n          <Id>\n            <IBAN>{iban}</IBAN>\n          </Id>\n        </CdtrAcct>\n      </CdtTrfTxInf>\n"
            );
        }
        x += "    </PmtInf>\n  </CstmrCdtTrfInitn>\n</Document>\n";
        x
    }

    const OK_IBAN: &str = "DE89370400440532013000";
    const TWO_TXS: &[Tx] = &[("E2E-1", "10.25", OK_IBAN), ("E2E-2", "20.25", OK_IBAN)];

    fn line_of(xml: &str, needle: &str) -> u32 {
        xml.lines().position(|l| l.contains(needle)).unwrap() as u32 + 1
    }

    #[test]
    fn a_consistent_file_has_no_warnings() {
        let xml = pain001(("2", "30.50"), ("2", "30.50"), "2026-10-12", TWO_TXS);
        assert_eq!(check(&xml, TODAY), vec![]);
    }

    #[test]
    fn control_sums_are_compared_as_decimals() {
        let xml = pain001(
            ("2", "30.5"),
            ("2", "30.50"),
            "2026-10-12",
            &[("A", "10.5", OK_IBAN), ("B", "20", OK_IBAN)],
        );
        assert_eq!(check(&xml, TODAY), vec![]);
    }

    #[test]
    fn wrong_transaction_counts_are_reported_at_their_lines() {
        let xml = pain001(("3", "30.50"), ("1", "30.50"), "2026-10-12", TWO_TXS);
        let w = check(&xml, TODAY);
        assert_eq!(w.len(), 2, "{w:?}");
        assert_eq!(
            w[0].text,
            "GrpHdr/NbOfTxs is 3, but the file contains 2 transactions."
        );
        assert_eq!(w[0].line, Some(line_of(&xml, "<NbOfTxs>3")));
        assert_eq!(
            w[1].text,
            "PmtInf/NbOfTxs is 1, but this payment block contains 2 transactions."
        );
        assert!(w.iter().all(|m| m.severity == Severity::Warning));
    }

    #[test]
    fn wrong_control_sums_are_reported() {
        let xml = pain001(("2", "31.00"), ("2", "30.00"), "2026-10-12", TWO_TXS);
        let texts: Vec<String> = check(&xml, TODAY).into_iter().map(|m| m.text).collect();
        assert_eq!(
            texts,
            vec![
                "GrpHdr/CtrlSum is 31.00, but the transaction amounts add up to 30.50.",
                "PmtInf/CtrlSum is 30.00, but the amounts in this payment block add up to 30.50.",
            ]
        );
    }

    #[test]
    fn a_wrong_iban_check_digit_is_reported() {
        let xml = pain001(
            ("2", "30.50"),
            ("2", "30.50"),
            "2026-10-12",
            &[
                ("A", "10.25", OK_IBAN),
                ("B", "20.25", "DE89370400440532013001"),
            ],
        );
        let w = check(&xml, TODAY);
        assert_eq!(w.len(), 1, "{w:?}");
        assert!(w[0].text.contains("check digits"), "{}", w[0].text);
        assert_eq!(w[0].line, Some(line_of(&xml, "532013001")));
    }

    #[test]
    fn a_past_execution_date_is_reported_but_today_and_asap_are_not() {
        let past = pain001(("2", "30.50"), ("2", "30.50"), "2026-10-01", TWO_TXS);
        let w = check(&past, TODAY);
        assert_eq!(w.len(), 1, "{w:?}");
        assert_eq!(
            w[0].text,
            "Requested execution date 2026-10-01 is in the past."
        );
        for date in [TODAY, "1999-01-01"] {
            let xml = pain001(("2", "30.50"), ("2", "30.50"), date, TWO_TXS);
            assert_eq!(check(&xml, TODAY), vec![], "date {date}");
        }
    }

    #[test]
    fn a_duplicate_end_to_end_id_is_reported_at_the_repeat() {
        let xml = pain001(
            ("2", "30.50"),
            ("2", "30.50"),
            "2026-10-12",
            &[("E2E-1", "10.25", OK_IBAN), ("E2E-1", "20.25", OK_IBAN)],
        );
        let w = check(&xml, TODAY);
        assert_eq!(w.len(), 1, "{w:?}");
        let first = xml.lines().position(|l| l.contains("E2E-1")).unwrap() as u32 + 1;
        assert_eq!(
            w[0].text,
            format!("EndToEndId 'E2E-1' is used more than once (first on line {first}).")
        );
        assert!(w[0].line.unwrap() > first);
    }

    #[test]
    fn notprovided_end_to_end_ids_may_repeat() {
        let xml = pain001(
            ("2", "30.50"),
            ("2", "30.50"),
            "2026-10-12",
            &[
                ("NOTPROVIDED", "10.25", OK_IBAN),
                ("NOTPROVIDED", "20.25", OK_IBAN),
            ],
        );
        assert_eq!(check(&xml, TODAY), vec![]);
    }

    #[test]
    fn direct_debits_use_the_collection_date_and_their_own_amounts() {
        let xml = "<Document xmlns=\"urn:iso:std:iso:20022:tech:xsd:pain.008.001.02\">\n<CstmrDrctDbtInitn>\n<GrpHdr>\n<NbOfTxs>1</NbOfTxs>\n<CtrlSum>5.00</CtrlSum>\n</GrpHdr>\n<PmtInf>\n<ReqdColltnDt>2026-10-02</ReqdColltnDt>\n<DrctDbtTxInf>\n<PmtId>\n<EndToEndId>D1</EndToEndId>\n</PmtId>\n<InstdAmt Ccy=\"EUR\">5.00</InstdAmt>\n</DrctDbtTxInf>\n</PmtInf>\n</CstmrDrctDbtInitn>\n</Document>\n";
        let texts: Vec<String> = check(xml, TODAY)
            .into_iter()
            .filter(|m| m.severity == Severity::Warning) // not the DK rule errors
            .map(|m| m.text)
            .collect();
        assert_eq!(
            texts,
            vec!["Requested collection date 2026-10-02 is in the past."]
        );
    }

    /// A pain.008 with one PmtInf: its collection date and mandate signature dates.
    fn pain008(collection: &str, signatures: &[&str]) -> String {
        let mut x = format!("<Document xmlns=\"urn:iso:std:iso:20022:tech:xsd:pain.008.001.08\">\n<CstmrDrctDbtInitn>\n<PmtInf>\n<ReqdColltnDt>{collection}</ReqdColltnDt>\n");
        for (i, date) in signatures.iter().enumerate() {
            x += &format!("<DrctDbtTxInf>\n<PmtId>\n<EndToEndId>D{i}</EndToEndId>\n</PmtId>\n<DrctDbtTx>\n<MndtRltdInf>\n<DtOfSgntr>{date}</DtOfSgntr>\n</MndtRltdInf>\n</DrctDbtTx>\n</DrctDbtTxInf>\n");
        }
        x + "</PmtInf>\n</CstmrDrctDbtInitn>\n</Document>\n"
    }

    fn signature_warnings(xml: &str) -> Vec<Message> {
        check(xml, TODAY)
            .into_iter()
            .filter(|m| m.text.starts_with("Mandate signature date"))
            .collect()
    }

    #[test]
    fn a_signature_date_after_the_collection_or_in_the_future_is_reported() {
        // Signed before the collection, or on the same day.
        let ok = pain008("2026-10-12", &["2026-10-08", "2020-01-31"]);
        assert_eq!(signature_warnings(&ok), vec![]);
        assert_eq!(
            signature_warnings(&pain008("2026-10-09", &["2026-10-09"])),
            vec![]
        );
        let xml = pain008("2026-10-02", &["2026-10-05"]);
        let out = signature_warnings(&xml);
        assert_eq!(out.len(), 1, "{out:?}");
        assert_eq!(out[0].severity, Severity::Warning);
        assert_eq!(out[0].line, Some(line_of(&xml, "<DtOfSgntr>")));
        assert_eq!(
            out[0].text,
            "Mandate signature date 2026-10-05 is after the collection date 2026-10-02."
        );
        let out = signature_warnings(&pain008("2026-10-12", &["2026-10-10"]));
        assert_eq!(
            out[0].text,
            "Mandate signature date 2026-10-10 is in the future."
        );
    }

    #[test]
    fn an_implausibly_old_signature_date_is_reported() {
        // Migrated pre-SEPA mandates keep their old date.
        let ok = pain008("2026-12-22", &["1960-01-01", "1987-04-30"]);
        assert_eq!(signature_warnings(&ok), vec![]);
        let xml = pain008("2026-12-22", &["0226-12-15"]);
        let out = signature_warnings(&xml);
        assert_eq!(out.len(), 1, "{out:?}");
        assert_eq!(out[0].severity, Severity::Warning);
        assert_eq!(out[0].line, Some(line_of(&xml, "<DtOfSgntr>")));
        assert_eq!(
            out[0].text,
            "Mandate signature date 0226-12-15 is implausibly old."
        );
        assert!(out[0].hint.as_deref().unwrap().contains("1960s"));
        let out = signature_warnings(&pain008("2026-12-22", &["1959-12-31"]));
        assert_eq!(out.len(), 1, "{out:?}");
    }

    #[test]
    fn every_wrong_signature_date_is_reported_on_its_own_line() {
        // Each typo is shown where it is, not tallied into "N more".
        let xml = pain008(
            "2026-10-02",
            &[
                "2026-10-05",
                "2026-01-01",
                "0226-12-15",
                "9999-12-31",
                "2026-10-06",
            ],
        );
        let out = signature_warnings(&xml);
        let texts: Vec<&str> = out.iter().map(|m| m.text.as_str()).collect();
        assert_eq!(
            texts,
            vec![
                "Mandate signature date 2026-10-05 is after the collection date 2026-10-02.",
                "Mandate signature date 0226-12-15 is implausibly old.",
                "Mandate signature date 9999-12-31 is in the future.",
                "Mandate signature date 2026-10-06 is after the collection date 2026-10-02.",
            ]
        );
        let lines: Vec<Option<u32>> = out.iter().map(|m| m.line).collect();
        let at = |date: &str| Some(line_of(&xml, &format!("<DtOfSgntr>{date}")));
        assert_eq!(
            lines,
            vec![
                at("2026-10-05"),
                at("0226-12-15"),
                at("9999-12-31"),
                at("2026-10-06")
            ]
        );
    }

    #[test]
    fn past_dates_in_many_payment_blocks_are_each_reported() {
        let block = |d: &str| {
            format!(
                "<PmtInf>
<ReqdColltnDt>{d}</ReqdColltnDt>
</PmtInf>
"
            )
        };
        let xml = format!(
            "<Document xmlns=\"urn:iso:std:iso:20022:tech:xsd:pain.008.001.02\">
<CstmrDrctDbtInitn>
{}{}{}</CstmrDrctDbtInitn>
</Document>
",
            block("2026-10-01"),
            block("2026-10-02"),
            block("2026-10-03"),
        );
        let w = check(&xml, TODAY);
        let texts: Vec<&str> = w.iter().map(|m| m.text.as_str()).collect();
        assert_eq!(
            texts,
            vec![
                "Requested collection date 2026-10-01 is in the past.",
                "Requested collection date 2026-10-02 is in the past.",
                "Requested collection date 2026-10-03 is in the past.",
            ]
        );
        let lines: Vec<Option<u32>> = w.iter().map(|m| m.line).collect();
        assert_eq!(lines, vec![Some(4), Some(7), Some(10)]);
    }

    #[test]
    fn other_message_types_only_get_the_iban_check() {
        let xml = "<Document xmlns=\"urn:iso:std:iso:20022:tech:xsd:camt.054.001.08\">\n<BkToCstmrDbtCdtNtfctn>\n<GrpHdr>\n<NbOfTxs>9</NbOfTxs>\n</GrpHdr>\n<Ntfctn>\n<Acct>\n<Id>\n<IBAN>DE89370400440532013001</IBAN>\n</Id>\n</Acct>\n</Ntfctn>\n</BkToCstmrDbtCdtNtfctn>\n</Document>\n";
        let w = check(xml, TODAY);
        assert_eq!(w.len(), 1, "{w:?}");
        assert!(w[0].text.contains("check digits"));
    }

    #[test]
    fn calendar_dates_from_days_since_epoch() {
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(19_358), (2023, 1, 1));
        assert_eq!(civil_from_days(20_735), (2026, 10, 9));
        assert_eq!(today().len(), 10);
    }

    #[test]
    fn amounts_display_with_at_least_two_decimals() {
        let show = |s: &str| Amount::parse(s).unwrap().display();
        assert_eq!(show("30.5"), "30.50");
        assert_eq!(show("7"), "7.00");
        assert_eq!(show("0.125"), "0.125");
        assert_eq!(Amount(-3_050_000).display_signed(), "-30.50");
        assert_eq!(Amount(3_050_000).display_signed(), "30.50");
        assert!(Amount::parse("1,5").is_none());
    }

    #[test]
    fn iban_check_digits() {
        assert!(iban_is_valid("DE89370400440532013000"));
        assert!(iban_is_valid("CH9300762011623852957"));
        assert!(!iban_is_valid("DE89370400440532013001"));
        assert!(!iban_is_valid("XX"));
    }

    #[test]
    fn dk_rule_violations_are_reported_as_errors() {
        let xml = "<Document xmlns=\"urn:iso:std:iso:20022:tech:xsd:pain.008.001.08\"><CstmrDrctDbtInitn>\
            <AmdmntInfDtls><OrgnlDbtrAcct><Id><Othr><Id>SMNDA</Id></Othr></Id></OrgnlDbtrAcct>\
            <OrgnlDbtrAgt><FinInstnId><BICFI>COBADEFFXXX</BICFI></FinInstnId></OrgnlDbtrAgt></AmdmntInfDtls>\
            </CstmrDrctDbtInitn></Document>";
        let out = check(xml, TODAY);
        assert_eq!(out.len(), 1, "{out:?}");
        assert_eq!(out[0].severity, Severity::Error);
    }

    #[test]
    fn warnings_are_written_in_the_chosen_language() {
        let _german = crate::i18n::scope(crate::i18n::Lang::De);
        let past = pain001(("3", "30.50"), ("2", "30.50"), "2026-10-01", TWO_TXS);
        let texts: Vec<String> = check(&past, TODAY).into_iter().map(|m| m.text).collect();
        assert_eq!(
            texts,
            [
                "GrpHdr/NbOfTxs ist 3, aber die Datei enthält 2 Transaktionen.",
                "Das gewünschte Ausführungsdatum 2026-10-01 liegt in der Vergangenheit.",
            ]
        );
    }
}

//! Usage rules of the German banking industry (DK, "DFÜ-Abkommen Anlage 3"
//! V3.9, column "EPC-/DK-Regeln") that the XSD can't express. A file that
//! breaks them is schema-valid, but banks may reject it, so they are errors.
//! Three findings are warnings: wrong RF check digits in a creditor reference
//! (banks needn't check them), a scheme code that isn't in the ISO code list
//! this app knows (the list grows), and a MsgId that two files of a run share.
//!
//! The rules cover SEPA credit transfers and direct debits (pain.001,
//! pain.008). Swiss files and the DK urgent/foreign credit transfer subsets
//! have rules of their own and are skipped.

use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};

use quick_xml::events::{BytesStart, Event};
use quick_xml::reader::Reader;

use serde::{Deserialize, Serialize};

use crate::i18n::{t, tr};
use crate::model::{Message, Severity};
use crate::plausibility::{iban_is_valid, LineCounter};
use crate::schema::Variant;
use crate::validator;

const PAIN001: &str = "urn:iso:std:iso:20022:tech:xsd:pain.001.";
const PAIN008: &str = "urn:iso:std:iso:20022:tech:xsd:pain.008.";

/// References whose characters the DK schemas restrict further (no umlauts,
/// & * $ %) and that must not start or end with "/" or contain "//" (EPC230-15).
const IDS: &[&str] = &[
    "MsgId",
    "PmtInfId",
    "InstrId",
    "EndToEndId",
    "MndtId",
    "OrgnlMndtId",
];

/// EU and EEA countries, plus EU regions that have ISO codes of their own.
const EEA: &[&str] = &[
    "AT", "BE", "BG", "CY", "CZ", "DE", "DK", "EE", "ES", "FI", "FR", "GR", "HR", "HU", "IE", "IT",
    "LT", "LU", "LV", "MT", "NL", "PL", "PT", "RO", "SE", "SI", "SK", // EU
    "IS", "LI", "NO", // EEA
    "AX", "GF", "GP", "MF", "MQ", "RE", "YT", // EU regions
];

fn chars_hint() -> &'static str {
    t(
        "Allowed are a-z, A-Z, 0-9, space and ' : ? , - ( + . ) /. \
         Banks also accept Ä Ö Ü ä ö ü ß & * $ %. They may replace other characters or reject the file.",
        "Erlaubt sind a-z, A-Z, 0-9, Leerzeichen und ' : ? , - ( + . ) /. \
         Banken akzeptieren auch Ä Ö Ü ä ö ü ß & * $ %. Andere Zeichen können sie ersetzen oder die Datei ablehnen.",
    )
}

fn id_chars_hint() -> &'static str {
    t(
        "References and IDs allow only a-z, A-Z, 0-9, space and ' : ? , - ( + . ) /.",
        "Referenzen und IDs erlauben nur a-z, A-Z, 0-9, Leerzeichen und ' : ? , - ( + . ) /.",
    )
}

/// Parties whose names DK limits to 70 characters and whose postal addresses
/// need a town and country.
const PARTIES: &[&str] = &[
    "InitgPty",
    "Dbtr",
    "Cdtr",
    "UltmtDbtr",
    "UltmtCdtr",
    "OrgnlCdtrSchmeId",
];

/// Scheme codes for an organisation's `Othr` identification: the ISO 20022
/// external code set ExternalOrganisationIdentification1Code, edition 2Q2026
/// (iso20022.org, "External Code Sets"; a new edition comes each quarter).
const ORGANISATION_CODES: &[&str] = &[
    "BANK", "BDID", "BOID", "CBID", "CHID", "CINC", "COID", "CUST", "DUNS", "EMPL", "GS1G", "SREN",
    "SRET", "TXID", "USID",
];

fn organisation_codes_hint() -> &'static str {
    t(
        "Codes this app knows: BANK, BDID, BOID, CBID, CHID, CINC, COID, CUST, DUNS, EMPL, GS1G, \
         SREN, SRET, TXID, USID. ISO adds codes over time; use Prtry for a name of your own.",
        "Codes, die diese App kennt: BANK, BDID, BOID, CBID, CHID, CINC, COID, CUST, DUNS, EMPL, \
         GS1G, SREN, SRET, TXID, USID. ISO ergänzt die Liste laufend; für eine eigene Bezeichnung \
         Prtry verwenden.",
    )
}

/// Scheme codes for a person's `Othr` identification: the ISO 20022 external
/// code set ExternalPersonIdentification1Code, edition 2Q2026.
const PERSON_CODES: &[&str] = &[
    "ARNU", "BANK", "CCPT", "CUST", "DRLC", "EMPL", "NIDN", "POID", "SOSE", "TELE", "TXID",
];

fn person_codes_hint() -> &'static str {
    t(
        "Codes this app knows: ARNU, BANK, CCPT, CUST, DRLC, EMPL, NIDN, POID, SOSE, TELE, TXID. \
         ISO adds codes over time; use Prtry for a name of your own.",
        "Codes, die diese App kennt: ARNU, BANK, CCPT, CUST, DRLC, EMPL, NIDN, POID, SOSE, TELE, \
         TXID. ISO ergänzt die Liste laufend; für eine eigene Bezeichnung Prtry verwenden.",
    )
}

/// Groups of DK rules that can be switched off in the app's settings.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Group {
    /// Character set (also in IDs) and namespace prefixes.
    Characters,
    /// Slashes at the start or end of references and IDs, or "//", and a MsgId
    /// shared by two files of a run.
    References,
    /// Service level, local instrument, CORE/B2B and elements on one level only.
    PaymentType,
    /// Creditor identifier and mandate amendments.
    Creditor,
    /// Name lengths, amounts, control sums and the direct debit currency.
    AmountsNames,
    /// Postal addresses and remittance information.
    AddressesRemittance,
    /// Accounts as IBAN, banks by BIC or NOTPROVIDED, and party identifications.
    AccountsParties,
}

/// A finding with the rule group it belongs to.
type Findings = Vec<(Group, Message)>;

/// Check a (formatted) document against all DK usage rules.
#[cfg(test)]
pub fn check(xml: &str) -> Vec<Message> {
    check_without(xml, &[])
}

/// Check a (formatted) document against the DK usage rules, except those in
/// the `disabled` groups.
pub fn check_without(xml: &str, disabled: &[Group]) -> Vec<Message> {
    let Some((kind, iso2019)) = Kind::of(xml) else {
        return Vec::new();
    };
    let mut rules = Rules::new(kind, iso2019);
    let mut reader = Reader::from_str(xml);
    let mut lines = LineCounter::new(xml);
    let mut stack: Vec<String> = Vec::new();
    loop {
        let line = lines.at(reader.buffer_position() as usize);
        match reader.read_event() {
            Ok(Event::Start(e)) => {
                let name = rules.element(&e, &stack, line);
                stack.push(name);
            }
            Ok(Event::Empty(e)) => {
                let name = rules.element(&e, &stack, line);
                stack.push(name);
                rules.end(&stack);
                stack.pop();
            }
            Ok(Event::End(_)) => {
                rules.end(&stack);
                stack.pop();
            }
            Ok(Event::Text(t)) => {
                if let Ok(v) = t.unescape() {
                    rules.text(&stack, &v, line);
                }
            }
            Ok(Event::CData(t)) => rules.text(&stack, &String::from_utf8_lossy(&t), line),
            Ok(Event::Eof) | Err(_) => break,
            Ok(_) => {}
        }
    }
    rules
        .finish()
        .into_iter()
        .filter(|(group, _)| !disabled.contains(group))
        .map(|(_, message)| message)
        .collect()
}

/// The MsgIds of the files validated in one run. DK Anlage 3: the MsgId
/// "dient zur Erkennung von doppelt eingereichten Dateien", so every message
/// needs a new one.
#[derive(Default)]
pub struct MessageIds(HashMap<String, FirstUse>);

/// The first file of a run that used a MsgId.
struct FirstUse {
    file: String,
    path: String,
    /// Hash of the formatted text, to tell a copy from another file.
    content: u64,
}

impl MessageIds {
    /// A warning if another file of this run already used this file's MsgId.
    /// Only for the files the DK rules apply to, and not if `disabled` holds
    /// the references group.
    pub fn check(
        &mut self,
        xml: &str,
        file: &str,
        path: &str,
        disabled: &[Group],
    ) -> Option<Message> {
        if disabled.contains(&Group::References) {
            return None;
        }
        Kind::of(xml)?;
        let (id, line) = message_id(xml)?;
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        xml.hash(&mut hasher);
        let content = hasher.finish();
        let Some(first) = self.0.get(&id) else {
            let first = FirstUse {
                file: file.to_string(),
                path: path.to_string(),
                content,
            };
            self.0.insert(id, first);
            return None;
        };
        if first.path == path {
            return None;
        }
        let (text, hint) = if first.content == content {
            (
                tr!(
                    "MsgId '{id}' is also used by {}, which has the same content; this file is \
                     a copy (DK rules).",
                    "MsgId '{id}' wird auch von {} verwendet, die denselben Inhalt hat; diese \
                     Datei ist eine Kopie (DK-Regeln).",
                    first.file
                ),
                t(
                    "Banks use the MsgId to detect files that were submitted twice. Submit only \
                     one of the two files.",
                    "Banken erkennen an der MsgId doppelt eingereichte Dateien. Nur eine der \
                     beiden Dateien einreichen.",
                ),
            )
        } else {
            (
                tr!(
                    "MsgId '{id}' is also used by {}, which has other content; every file needs \
                     a MsgId of its own (DK rules).",
                    "MsgId '{id}' wird auch von {} verwendet, die einen anderen Inhalt hat; jede \
                     Datei braucht eine eigene MsgId (DK-Regeln).",
                    first.file
                ),
                t(
                    "Banks use the MsgId to detect files that were submitted twice and may \
                     reject the second one. Give this file a new MsgId, or submit only the right \
                     one if it replaces the other.",
                    "Banken erkennen an der MsgId doppelt eingereichte Dateien und können die \
                     zweite ablehnen. Dieser Datei eine neue MsgId geben oder nur die richtige \
                     einreichen, falls sie die andere ersetzt.",
                ),
            )
        };
        Some(Message {
            severity: Severity::Warning,
            text,
            line: Some(line),
            column: None,
            hint: Some(hint.into()),
        })
    }
}

/// GrpHdr/MsgId of a (formatted) document, with its line.
fn message_id(xml: &str) -> Option<(String, u32)> {
    let mut reader = Reader::from_str(xml);
    let mut lines = LineCounter::new(xml);
    let mut stack: Vec<String> = Vec::new();
    loop {
        let line = lines.at(reader.buffer_position() as usize);
        match reader.read_event() {
            Ok(Event::Start(e)) => {
                stack.push(String::from_utf8_lossy(e.local_name().as_ref()).into_owned())
            }
            Ok(Event::End(_)) => {
                if stack.pop().as_deref() == Some("GrpHdr") {
                    return None;
                }
            }
            Ok(Event::Text(t)) if ends_with(&stack, &["GrpHdr", "MsgId"]) => {
                let id = t.unescape().ok()?.trim().to_string();
                return (!id.is_empty()).then_some((id, line));
            }
            Ok(Event::Eof) | Err(_) => return None,
            Ok(_) => {}
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kind {
    CreditTransfer,
    DirectDebit,
}

impl Kind {
    /// The kind of SEPA file the rules apply to, or None for anything else, and
    /// whether it is an ISO 2019 version (pain.001.001.09, pain.008.001.08 or
    /// later), for which DK requires structured postal addresses.
    fn of(xml: &str) -> Option<(Self, bool)> {
        let bytes = xml.as_bytes();
        let ns = validator::namespace_in(bytes)?;
        let kind = if ns.starts_with(PAIN008) {
            Kind::DirectDebit
        } else if ns.starts_with(PAIN001) {
            Kind::CreditTransfer
        } else {
            return None;
        };
        if validator::is_swiss(bytes) {
            return None;
        }
        if kind == Kind::CreditTransfer
            && validator::dk_credit_transfer_kind(bytes) != Variant::Standard
        {
            return None;
        }
        let version: u32 = ns.rsplit('.').next()?.parse().ok()?;
        let iso2019 = match kind {
            Kind::CreditTransfer => version >= 9,
            Kind::DirectDebit => version >= 8,
        };
        Some((kind, iso2019))
    }
}

/// True if the innermost elements of `stack` are `tail`.
fn ends_with(stack: &[String], tail: &[&str]) -> bool {
    stack.len() >= tail.len()
        && stack[stack.len() - tail.len()..]
            .iter()
            .zip(tail)
            .all(|(a, b)| a == b)
}

fn error(out: &mut Findings, group: Group, line: u32, text: String, hint: &str) {
    out.push((
        group,
        Message {
            severity: Severity::Error,
            text,
            line: Some(line),
            column: None,
            hint: Some(hint.into()),
        },
    ));
}

struct Rules {
    kind: Kind,
    /// ISO 2019 versions: postal addresses need a town and country.
    iso2019: bool,
    out: Findings,
    prefix_reported: bool,
    block: Block,
    tx: Option<Tx>,
    mandate: Option<Mandate>,
    amendment: Option<Amendment>,
    /// The first direct debit type (CORE/B2B) and its line, for the mixing rule.
    first_type: Option<(String, u32)>,
    mixing_reported: bool,
    /// Invalid creditor identifiers already reported (each once).
    bad_creditor_ids: HashSet<String>,
    remittance: Option<Remittance>,
    structured: Option<Structured>,
    address: Option<Address>,
    party_id: Option<PartyId>,
    bank: Option<Bank>,
}

impl Rules {
    fn new(kind: Kind, iso2019: bool) -> Self {
        Rules {
            kind,
            iso2019,
            out: Vec::new(),
            prefix_reported: false,
            block: Block::default(),
            tx: None,
            mandate: None,
            amendment: None,
            first_type: None,
            mixing_reported: false,
            bad_creditor_ids: HashSet::new(),
            remittance: None,
            structured: None,
            address: None,
            party_id: None,
            bank: None,
        }
    }

    fn finish(self) -> Findings {
        self.out
    }

    /// A DK rule error that may repeat throughout a file: each one is reported
    /// at its own line, so every place can be found and fixed.
    fn repeat(
        &mut self,
        group: Group,
        line: u32,
        text: impl FnOnce() -> String,
        hint: &'static str,
    ) {
        let source = t("DK rules", "DK-Regeln");
        self.repeat_as(group, (Severity::Error, source), line, text, hint);
    }

    fn repeat_as(
        &mut self,
        group: Group,
        (severity, source): (Severity, &'static str),
        line: u32,
        text: impl FnOnce() -> String,
        hint: &'static str,
    ) {
        let message = Message {
            severity,
            text: format!("{} ({source}).", text()),
            line: Some(line),
            column: None,
            hint: Some(hint.into()),
        };
        self.out.push((group, message));
    }

    /// An element starts; returns its local name.
    fn element(&mut self, e: &BytesStart, stack: &[String], line: u32) -> String {
        // DK Anlage 3, "Setzen von individuellen Präfixen".
        if !self.prefix_reported && e.name().prefix().is_some() {
            self.prefix_reported = true;
            error(
                &mut self.out,
                Group::Characters,
                line,
                tr!(
                    "<{}> has a namespace prefix; DK files must not use prefixes (DK rules).",
                    "<{}> hat ein Namespace-Präfix; DK-Dateien dürfen keine Präfixe verwenden (DK-Regeln).",
                    String::from_utf8_lossy(e.name().as_ref())
                ),
                t(
                    "Declare the namespace as xmlns=\"…\" on <Document> and write the elements \
                     without a prefix. Banks may reject files with prefixes.",
                    "Den Namespace als xmlns=\"…\" an <Document> angeben und die Elemente ohne \
                     Präfix schreiben. Banken können Dateien mit Präfixen ablehnen.",
                ),
            );
        }
        let name = String::from_utf8_lossy(e.local_name().as_ref()).into_owned();
        if self.kind == Kind::DirectDebit && name == "InstdAmt" {
            let ccy = e
                .try_get_attribute("Ccy")
                .ok()
                .flatten()
                .and_then(|a| a.unescape_value().ok().map(|v| v.trim().to_string()));
            if let Some(ccy) = ccy.filter(|c| c != "EUR") {
                self.repeat(
                    Group::AmountsNames,
                    line,
                    || {
                        tr!(
                            "InstdAmt is in {ccy}; SEPA direct debits are in EUR",
                            "InstdAmt ist in {ccy}; SEPA-Lastschriften lauten auf EUR"
                        )
                    },
                    t(
                        "Collect SEPA direct debits in EUR only.",
                        "SEPA-Lastschriften nur in EUR einziehen.",
                    ),
                );
            }
        }
        self.start(&name, stack, line);
        name
    }

    fn start(&mut self, name: &str, stack: &[String], line: u32) {
        if let Some(a) = self.amendment.as_mut() {
            a.start(name, stack, line);
        }
        let parent = stack.last().map(String::as_str);
        match (parent, name) {
            (_, "PmtInf") => self.block = Block::default(),
            (Some("PmtInf"), "PmtTpInf") => self.block.payment_type = true,
            (Some("PmtInf"), "CdtrSchmeId") => self.block.scheme_id = true,
            (_, "CdtTrfTxInf" | "DrctDbtTxInf") => {
                self.tx = Some(Tx {
                    line,
                    ..Tx::default()
                })
            }
            (_, "MndtRltdInf") => self.mandate = Some(Mandate::default()),
            (_, "AmdmntInfDtls") => {
                if let Some(m) = self.mandate.as_mut() {
                    m.details = true;
                }
                self.amendment = Some(Amendment::default());
            }
            (Some("PmtInf"), "UltmtDbtr" | "UltmtCdtr") => self.block.ultimate = true,
            (Some("PmtInf"), "ChrgBr") => self.block.charge_bearer = true,
            (_, "RmtInf") => self.remittance = Some(Remittance::default()),
            (Some("RmtInf"), "Ustrd") => {
                if let Some(r) = self.remittance.as_mut() {
                    r.unstructured.push(line);
                }
            }
            (Some("PstlAdr"), "TwnNm" | "Ctry" | "AdrLine") => {
                if let Some(a) = self.address.as_mut() {
                    match name {
                        "TwnNm" => a.town = true,
                        "Ctry" => a.country = true,
                        _ => a.lines += 1,
                    }
                }
            }
            // DK Anlage 3: "Es muss eine IBAN angegeben werden."
            (Some("Id"), "Othr")
                if ends_with(stack, &["DbtrAcct", "Id"])
                    || ends_with(stack, &["CdtrAcct", "Id"]) =>
            {
                let account = stack[stack.len() - 2].clone();
                self.repeat(
                    Group::AccountsParties,
                    line,
                    || {
                        tr!(
                            "{account} is given as Othr; SEPA accounts must be an IBAN",
                            "{account} ist als Othr angegeben; SEPA-Konten müssen eine IBAN sein"
                        )
                    },
                    t(
                        "Give the account as <Id><IBAN>…</IBAN></Id>. Account numbers in Othr \
                         are not allowed in SEPA payments.",
                        "Das Konto als <Id><IBAN>…</IBAN></Id> angeben. Kontonummern in Othr \
                         sind in SEPA-Zahlungen nicht erlaubt.",
                    ),
                );
            }
            // DK Anlage 3: the creditor's bank in a credit transfer is a BIC only.
            (Some("FinInstnId"), "Othr")
                if self.kind == Kind::CreditTransfer
                    && ends_with(stack, &["CdtrAgt", "FinInstnId"]) =>
            {
                self.repeat(
                    Group::AccountsParties,
                    line,
                    || {
                        t(
                            "CdtrAgt is given as Othr; a SEPA credit transfer allows only the BIC there",
                            "CdtrAgt ist als Othr angegeben; eine SEPA-Überweisung erlaubt dort nur den BIC",
                        )
                        .into()
                    },
                    t(
                        "Give the creditor's bank as a BIC or leave CdtrAgt out; the IBAN is enough.",
                        "Die Bank des Zahlungsempfängers als BIC angeben oder CdtrAgt weglassen; die IBAN genügt.",
                    ),
                );
            }
            (Some(agent @ ("DbtrAgt" | "CdtrAgt" | "OrgnlDbtrAgt")), "FinInstnId") => {
                self.bank = Some(Bank {
                    agent: agent.to_string(),
                    line,
                    ..Bank::default()
                })
            }
            // DK Anlage 3: "entweder <BICFI> oder <Othr><Id>". The ISO schema
            // also allows a clearing code, the LEI, a name and an address.
            (Some("FinInstnId"), _) => {
                let agent = self.bank.as_mut().and_then(|bank| match name {
                    "BICFI" | "BIC" => {
                        bank.bic = true;
                        None
                    }
                    "Othr" => {
                        bank.other = true;
                        None
                    }
                    _ => Some(bank.agent.clone()),
                });
                if let Some(agent) = agent {
                    self.repeat(
                        Group::AccountsParties,
                        line,
                        || {
                            tr!(
                                "{agent}/FinInstnId contains {name}; DK allows only the BIC \
                                 (or NOTPROVIDED in Othr) there",
                                "{agent}/FinInstnId enthält {name}; die DK erlaubt dort nur den \
                                 BIC (oder NOTPROVIDED in Othr)"
                            )
                        },
                        t(
                            "Identify the bank by its BIC alone. Clearing codes, LEIs, names and \
                             addresses of banks are for foreign payments, not SEPA payments.",
                            "Die Bank nur über ihren BIC angeben. Clearing-Codes, LEIs, Namen und \
                             Adressen von Banken gehören in Auslandszahlungen, nicht in \
                             SEPA-Zahlungen.",
                        ),
                    );
                }
            }
            (Some("Id"), "OrgId" | "PrvtId") if stack.len() >= 2 => {
                self.party_id = Some(PartyId {
                    owner: stack[stack.len() - 2].clone(),
                    private: name == "PrvtId",
                    line,
                    ..PartyId::default()
                })
            }
            (Some("OrgId" | "PrvtId"), _) => {
                if let Some(p) = self.party_id.as_mut() {
                    match name {
                        "AnyBIC" | "BICOrBEI" | "LEI" | "DtAndPlcOfBirth" => {
                            p.kinds.push(name.to_string())
                        }
                        "Othr" => p.others += 1,
                        _ => {}
                    }
                }
            }
            (Some(owner), "PstlAdr") if self.iso2019 && PARTIES.contains(&owner) => {
                self.address = Some(Address {
                    owner: owner.to_string(),
                    line,
                    ..Address::default()
                })
            }
            _ => {}
        }
        // DK Anlage 3, 2.2.1.7: the structured remittance information holds
        // only the creditor reference, at most 140 characters with its tags.
        if let Some(s) = self.structured.as_mut() {
            s.length += 2 * name.len() + 5; // <name> and </name>
        }
        if self.structured.is_some() {
            if parent == Some("Strd") && name != "CdtrRefInf" {
                self.repeat(
                    Group::AddressesRemittance,
                    line,
                    || {
                        tr!(
                            "Strd contains {name}; SEPA allows only CdtrRefInf there",
                            "Strd enthält {name}; SEPA erlaubt dort nur CdtrRefInf"
                        )
                    },
                    t(
                        "Structured remittance information may only hold the creditor reference \
                         (CdtrRefInf). Put other information in Ustrd instead.",
                        "Der strukturierte Verwendungszweck darf nur die Gläubigerreferenz \
                         (CdtrRefInf) enthalten. Andere Angaben gehören in Ustrd.",
                    ),
                );
            }
        } else if parent == Some("RmtInf") && name == "Strd" {
            self.structured = Some(Structured { line, length: 0 });
            if let Some(r) = self.remittance.as_mut() {
                r.structured.push(line);
            }
        }
        if let Some(tx) = self.tx.as_mut() {
            match (parent, name) {
                (Some("CdtTrfTxInf"), "UltmtDbtr") | (Some("DrctDbtTxInf"), "UltmtCdtr") => {
                    tx.ultimate = Some(line)
                }
                (Some("CdtTrfTxInf" | "DrctDbtTxInf"), "ChrgBr") => tx.charge_bearer = Some(line),
                (Some("CdtTrfTxInf" | "DrctDbtTxInf"), "PmtTpInf") => tx.payment_type = Some(line),
                (Some("DrctDbtTx"), "CdtrSchmeId") => tx.scheme_id = Some(line),
                (Some("DrctDbtTxInf"), "Dbtr") => tx.debtor = Some(line),
                (Some("Dbtr"), "PstlAdr") if ends_with(stack, &["DrctDbtTxInf", "Dbtr"]) => {
                    tx.debtor_address = true
                }
                _ => {}
            }
        }
    }

    /// The innermost element of `stack` ends.
    fn end(&mut self, stack: &[String]) {
        match stack.last().map(String::as_str) {
            Some("AmdmntInfDtls") => {
                if let Some(a) = self.amendment.take() {
                    a.finish(&mut self.out);
                }
            }
            Some("MndtRltdInf") => {
                if let Some(m) = self.mandate.take() {
                    m.finish(&mut self.out);
                }
            }
            Some("CdtTrfTxInf" | "DrctDbtTxInf") => {
                if let Some(tx) = self.tx.take() {
                    self.transaction(tx);
                }
            }
            Some("PmtInf") => {
                let ultimate = match self.kind {
                    Kind::CreditTransfer => "UltmtDbtr",
                    Kind::DirectDebit => "UltmtCdtr",
                };
                std::mem::take(&mut self.block).finish(&mut self.out, ultimate);
            }
            Some("RmtInf") => {
                if let Some(r) = self.remittance.take() {
                    self.remittance_finish(r);
                }
            }
            Some("Strd") => {
                if let Some(s) = self.structured.take() {
                    if s.length > 140 {
                        self.repeat(
                            Group::AddressesRemittance,
                            s.line,
                            || {
                                tr!(
                                    "Strd is {} characters long with its tags; SEPA allows at most 140",
                                    "Strd ist mit seinen Tags {} Zeichen lang; SEPA erlaubt höchstens 140",
                                    s.length
                                )
                            },
                            t(
                                "Counted are the tags and content inside <Strd>, without <Strd> \
                                 and </Strd> themselves.",
                                "Gezählt werden die Tags und der Inhalt innerhalb von <Strd>, \
                                 ohne <Strd> und </Strd> selbst.",
                            ),
                        );
                    }
                }
            }
            Some("PstlAdr") => {
                if let Some(a) = self.address.take() {
                    self.address_finish(a);
                }
            }
            Some("OrgId" | "PrvtId") => {
                if let Some(p) = self.party_id.take() {
                    self.party_id_finish(p);
                }
            }
            Some("FinInstnId") => {
                if let Some(bank) = self.bank.take().filter(|b| b.bic && b.other) {
                    let agent = bank.agent;
                    self.repeat(
                        Group::AccountsParties,
                        bank.line,
                        || {
                            tr!(
                                "{agent}/FinInstnId has both a BIC and Othr; DK allows one or \
                                 the other",
                                "{agent}/FinInstnId hat sowohl einen BIC als auch Othr; die DK \
                                 erlaubt nur eines von beiden"
                            )
                        },
                        t(
                            "Give the bank's BIC, or NOTPROVIDED in Othr/Id if you have no BIC.",
                            "Den BIC der Bank angeben oder NOTPROVIDED in Othr/Id, wenn kein BIC vorliegt.",
                        ),
                    );
                }
            }
            _ => {}
        }
    }

    /// DK Anlage 3, party identification: an organisation has either AnyBIC,
    /// LEI or one Othr (the debtor and ultimate debtor may combine them), a
    /// person either DtAndPlcOfBirth or one Othr.
    fn party_id_finish(&mut self, p: PartyId) {
        let id = if p.private { "PrvtId" } else { "OrgId" };
        let owner = &p.owner;
        if p.others > 1 {
            let others = p.others;
            self.repeat(
                Group::AccountsParties,
                p.line,
                || {
                    tr!(
                        "{owner}/Id/{id} has {others} Othr; DK allows at most 1",
                        "{owner}/Id/{id} hat {others} Othr; die DK erlaubt höchstens 1"
                    )
                },
                t(
                    "Keep one Othr identification per party.",
                    "Je Beteiligtem nur eine Othr-Identifikation angeben.",
                ),
            );
        }
        let may_combine = !p.private && matches!(owner.as_str(), "Dbtr" | "UltmtDbtr");
        if may_combine || p.kinds.len() + usize::from(p.others > 0) < 2 {
            return;
        }
        let mut found = p.kinds.clone();
        if p.others > 0 {
            found.push("Othr".into());
        }
        let found = found.join(t(" and ", " und "));
        let hint = if p.private {
            t(
                "Identify a person either by date and place of birth (DtAndPlcOfBirth) or by \
                 one Othr identification, not both.",
                "Eine Person entweder über Geburtsdatum und Geburtsort (DtAndPlcOfBirth) oder \
                 über eine Othr-Identifikation angeben, nicht beides.",
            )
        } else {
            t(
                "Identify an organisation by its BIC, its LEI or one Othr identification. Only \
                 the debtor and ultimate debtor may combine them.",
                "Eine Organisation über ihren BIC, ihre LEI oder eine Othr-Identifikation \
                 angeben. Nur Zahler und abweichender Zahler dürfen sie kombinieren.",
            )
        };
        self.repeat(
            Group::AccountsParties,
            p.line,
            || {
                tr!(
                    "{owner}/Id/{id} has {found}; DK allows only one of them",
                    "{owner}/Id/{id} hat {found}; die DK erlaubt nur eines davon"
                )
            },
            hint,
        );
    }

    /// DK Anlage 3, 2.2.1.7: one Ustrd or one Strd, not both.
    fn remittance_finish(&mut self, r: Remittance) {
        if let Some(&line) = r.unstructured.get(1) {
            self.repeat(
                Group::AddressesRemittance,
                line,
                || {
                    t(
                        "RmtInf has more than one Ustrd",
                        "RmtInf hat mehr als ein Ustrd",
                    )
                    .into()
                },
                t(
                    "SEPA allows one Ustrd of up to 140 characters per transaction.",
                    "SEPA erlaubt je Transaktion ein Ustrd mit bis zu 140 Zeichen.",
                ),
            );
        }
        if let Some(&line) = r.structured.get(1) {
            self.repeat(
                Group::AddressesRemittance,
                line,
                || {
                    t(
                        "RmtInf has more than one Strd",
                        "RmtInf hat mehr als ein Strd",
                    )
                    .into()
                },
                t(
                    "SEPA allows one structured creditor reference per transaction.",
                    "SEPA erlaubt je Transaktion eine strukturierte Gläubigerreferenz.",
                ),
            );
        }
        if let (Some(_), Some(&line)) = (r.unstructured.first(), r.structured.first()) {
            self.repeat(
                Group::AddressesRemittance,
                line,
                || {
                    t(
                        "RmtInf has both Ustrd and Strd; SEPA allows one or the other",
                        "RmtInf hat sowohl Ustrd als auch Strd; SEPA erlaubt nur eines von beiden",
                    )
                    .into()
                },
                t(
                    "Give either the remittance text (Ustrd) or a structured creditor reference \
                     (Strd), not both.",
                    "Entweder den Verwendungszweck als Text (Ustrd) oder eine strukturierte \
                     Gläubigerreferenz (Strd) angeben, nicht beides.",
                ),
            );
        }
    }

    /// DK Anlage 3 from ISO 2019 (GBIC_5): a postal address has a town and a
    /// country, and at most 2 address lines.
    fn address_finish(&mut self, a: Address) {
        let missing = match (a.town, a.country) {
            (true, true) => None,
            (false, true) => Some("TwnNm"),
            (true, false) => Some("Ctry"),
            (false, false) => Some(t("TwnNm and Ctry", "TwnNm und Ctry")),
        };
        if let Some(missing) = missing {
            let owner = &a.owner;
            self.repeat(
                Group::AddressesRemittance,
                a.line,
                || {
                    tr!(
                        "{owner}/PstlAdr has no {missing}",
                        "{owner}/PstlAdr hat kein {missing}"
                    )
                },
                t(
                    "From pain.001.001.09 and pain.008.001.08 on (GBIC_5, since 5 Oct 2025) a \
                     postal address needs at least the town (TwnNm) and country (Ctry). Up to 2 \
                     AdrLine may add the rest, e.g. street and number.",
                    "Ab pain.001.001.09 und pain.008.001.08 (GBIC_5, seit 05.10.2025) braucht \
                     eine Postadresse mindestens den Ort (TwnNm) und das Land (Ctry). Bis zu 2 \
                     AdrLine dürfen den Rest ergänzen, z. B. Straße und Hausnummer.",
                ),
            );
        }
        if a.lines > 2 {
            let (owner, lines) = (&a.owner, a.lines);
            self.repeat(
                Group::AddressesRemittance,
                a.line,
                || {
                    tr!(
                        "{owner}/PstlAdr has {lines} AdrLine; DK allows at most 2",
                        "{owner}/PstlAdr hat {lines} AdrLine; die DK erlaubt höchstens 2"
                    )
                },
                t(
                    "Put street, building number and postcode in their own elements \
                     (StrtNm, BldgNb, PstCd) and keep at most 2 AdrLine.",
                    "Straße, Hausnummer und Postleitzahl in eigene Elemente schreiben \
                     (StrtNm, BldgNb, PstCd) und höchstens 2 AdrLine behalten.",
                ),
            );
        }
    }

    fn text(&mut self, stack: &[String], value: &str, line: u32) {
        if let Some(a) = self.amendment.as_mut() {
            a.text(stack, value);
        }
        let trimmed = value.trim();
        let Some(element) = stack.last().map(String::as_str) else {
            return;
        };
        if trimmed.is_empty() {
            return; // indentation between elements
        }
        if let Some(s) = self.structured.as_mut() {
            s.length += trimmed.chars().count();
        }
        self.content(stack, element, trimmed, line);
        if is_creditor_id(stack) {
            self.creditor_id(trimmed, line);
            return;
        }
        let is_id = IDS.contains(&element);
        self.characters(element, value, is_id, line);
        if is_id {
            self.slashes(element, trimmed, line);
        }
        if is_local_instrument(stack) {
            self.local_instrument(element, trimmed, line);
        }
        if self.kind == Kind::DirectDebit
            && ends_with(stack, &["PmtTpInf", "SvcLvl", "Cd"])
            && trimmed != "SEPA"
        {
            error(
                &mut self.out,
                Group::PaymentType,
                line,
                tr!(
                    "SvcLvl '{trimmed}' is not allowed; a SEPA direct debit has SEPA (DK rules).",
                    "SvcLvl '{trimmed}' ist nicht erlaubt; eine SEPA-Lastschrift hat SEPA (DK-Regeln)."
                ),
                t(
                    "Set PmtTpInf/SvcLvl/Cd to SEPA.",
                    "PmtTpInf/SvcLvl/Cd auf SEPA setzen.",
                ),
            );
        }
        if ends_with(stack, &["MndtRltdInf", "AmdmntInd"]) && matches!(trimmed, "true" | "1") {
            if let Some(m) = self.mandate.as_mut() {
                m.amendment = Some(line);
            }
        }
        if let Some(tx) = self.tx.as_mut() {
            if ends_with(stack, &["DrctDbtTxInf", "DbtrAgt", "FinInstnId", "BICFI"])
                || ends_with(stack, &["DrctDbtTxInf", "DbtrAgt", "FinInstnId", "BIC"])
            {
                tx.debtor_bic = Some(trimmed.to_string());
            }
            if ends_with(stack, &["DrctDbtTxInf", "DbtrAcct", "Id", "IBAN"]) {
                tx.debtor_iban = Some(trimmed.to_string());
            }
        }
    }

    /// Rules on single values: names, amounts, the creditor reference, the
    /// creditor identifier's scheme and the direct debit charge bearer.
    fn content(&mut self, stack: &[String], element: &str, value: &str, line: u32) {
        let parent = stack.len().checked_sub(2).map(|i| stack[i].as_str());
        match (parent, element) {
            (Some(party), "Nm") if PARTIES.contains(&party) => {
                let length = value.chars().count();
                if length > 70 {
                    self.repeat(
                        Group::AmountsNames,
                        line,
                        || {
                            tr!(
                                "{party}/Nm has {length} characters; DK allows at most 70",
                                "{party}/Nm hat {length} Zeichen; die DK erlaubt höchstens 70"
                            )
                        },
                        t(
                            "Shorten the name to 70 characters. The ISO schema allows 140, but \
                             the DK schemas and banks don't.",
                            "Den Namen auf 70 Zeichen kürzen. Das ISO-Schema erlaubt 140, die \
                             DK-Schemas und die Banken nicht.",
                        ),
                    );
                }
            }
            (_, "InstdAmt") => match amount_problem(value) {
                Some(Amount::Decimals) => self.repeat(
                    Group::AmountsNames,
                    line,
                    || {
                        tr!(
                            "InstdAmt {value} has more than 2 decimal places",
                            "InstdAmt {value} hat mehr als 2 Nachkommastellen"
                        )
                    },
                    t(
                        "SEPA amounts have at most 2 decimal places, e.g. 10.50.",
                        "SEPA-Beträge haben höchstens 2 Nachkommastellen, z. B. 10.50.",
                    ),
                ),
                Some(Amount::Range) => self.repeat(
                    Group::AmountsNames,
                    line,
                    || {
                        tr!(
                            "InstdAmt {value} is outside 0.01 to 999999999.99",
                            "InstdAmt {value} liegt außerhalb von 0.01 bis 999999999.99"
                        )
                    },
                    t(
                        "A SEPA amount is at least 0.01 and at most 999,999,999.99 EUR.",
                        "Ein SEPA-Betrag ist mindestens 0,01 EUR und höchstens 999.999.999,99 EUR.",
                    ),
                ),
                None => {}
            },
            (Some("CdOrPrtry"), "Cd" | "Prtry")
                if ends_with(stack, &["CdtrRefInf", "Tp", "CdOrPrtry", element])
                    && !(element == "Cd" && value == "SCOR") =>
            {
                self.repeat(
                    Group::AddressesRemittance,
                    line,
                    || {
                        tr!(
                            "CdtrRefInf type {element} '{value}' is not allowed; only Cd SCOR is",
                            "CdtrRefInf-Typ {element} '{value}' ist nicht erlaubt; nur Cd SCOR"
                        )
                    },
                    t(
                        "A structured creditor reference has the type Cd SCOR.",
                        "Eine strukturierte Gläubigerreferenz hat den Typ Cd SCOR.",
                    ),
                );
            }
            (Some("CdtrRefInf"), "Ref")
                if value.get(..2).is_some_and(|p| p.eq_ignore_ascii_case("RF"))
                    && !rf_reference_is_valid(value) =>
            {
                self.repeat_as(
                    Group::AddressesRemittance,
                    (Severity::Warning, "ISO 11649"),
                    line,
                    || {
                        tr!(
                            "Creditor reference '{value}' has wrong RF check digits or format",
                            "Gläubigerreferenz '{value}' hat falsche RF-Prüfziffern oder ein falsches Format"
                        )
                    },
                    t(
                        "An RF creditor reference is RF, 2 check digits (MOD 97-10) and up to 21 \
                         letters or digits. With wrong check digits the payee may not match the payment.",
                        "Eine RF-Gläubigerreferenz besteht aus RF, 2 Prüfziffern (MOD 97-10) und \
                         bis zu 21 Buchstaben oder Ziffern. Mit falschen Prüfziffern kann der \
                         Zahlungsempfänger die Zahlung womöglich nicht zuordnen.",
                    ),
                );
            }
            (Some("GrpHdr" | "PmtInf"), "CtrlSum")
                if matches!(amount_problem(value), Some(Amount::Decimals)) =>
            {
                self.repeat(
                    Group::AmountsNames,
                    line,
                    || {
                        tr!(
                            "CtrlSum {value} has more than 2 decimal places",
                            "CtrlSum {value} hat mehr als 2 Nachkommastellen"
                        )
                    },
                    t(
                        "SEPA control sums have at most 2 decimal places, like the amounts.",
                        "SEPA-Kontrollsummen haben wie die Beträge höchstens 2 Nachkommastellen.",
                    ),
                );
            }
            // DK Anlage 3: "Falls das BICFI-Feld nicht genutzt wird, ist hier die
            // Konstante NOTPROVIDED anzugeben." (CdtrAgt in a credit transfer
            // takes no Othr at all, see `start`.)
            (Some("Othr"), "Id") if value != "NOTPROVIDED" && self.is_agent_other(stack) => {
                let agent = stack[stack.len() - 4].clone();
                self.repeat(
                    Group::AccountsParties,
                    line,
                    || {
                        tr!(
                            "{agent} is identified by Othr/Id '{value}'; without a BIC only \
                             NOTPROVIDED is allowed",
                            "{agent} ist über Othr/Id '{value}' angegeben; ohne BIC ist nur \
                             NOTPROVIDED erlaubt"
                        )
                    },
                    t(
                        "Give the bank's BIC, or write NOTPROVIDED in FinInstnId/Othr/Id. Bank \
                         codes and other IDs are not allowed there.",
                        "Den BIC der Bank angeben oder NOTPROVIDED in FinInstnId/Othr/Id \
                         schreiben. Bankleitzahlen und andere IDs sind dort nicht erlaubt.",
                    ),
                );
            }
            (Some("SchmeNm"), "Cd")
                if ends_with(stack, &["OrgId", "Othr", "SchmeNm", "Cd"])
                    && !ORGANISATION_CODES.contains(&value) =>
            {
                self.scheme_code(value, false, line);
            }
            (Some("SchmeNm"), "Cd")
                if ends_with(stack, &["PrvtId", "Othr", "SchmeNm", "Cd"])
                    && !PERSON_CODES.contains(&value) =>
            {
                self.scheme_code(value, true, line);
            }
            (Some("SchmeNm"), "Prtry") if is_creditor_scheme_name(stack) && value != "SEPA" => {
                self.repeat(
                    Group::Creditor,
                    line,
                    || {
                        tr!(
                            "Creditor identifier scheme '{value}' must be SEPA",
                            "Schema der Gläubiger-ID '{value}' muss SEPA sein"
                        )
                    },
                    t(
                        "Set SchmeNm/Prtry of the creditor identifier to SEPA.",
                        "SchmeNm/Prtry der Gläubiger-ID auf SEPA setzen.",
                    ),
                );
            }
            (_, "ChrgBr") if self.kind == Kind::DirectDebit && value != "SLEV" => {
                self.repeat(
                    Group::PaymentType,
                    line,
                    || {
                        tr!(
                            "ChrgBr '{value}' is not allowed in a SEPA direct debit; only SLEV is",
                            "ChrgBr '{value}' ist in einer SEPA-Lastschrift nicht erlaubt; nur SLEV"
                        )
                    },
                    t(
                        "Use SLEV or leave ChrgBr out.",
                        "SLEV verwenden oder ChrgBr weglassen.",
                    ),
                );
            }
            _ => {}
        }
    }

    /// FinInstnId/Othr/Id of a debtor's or creditor's bank, where DK allows it.
    fn is_agent_other(&self, stack: &[String]) -> bool {
        ends_with(stack, &["DbtrAgt", "FinInstnId", "Othr", "Id"])
            || (self.kind == Kind::DirectDebit
                && ends_with(stack, &["CdtrAgt", "FinInstnId", "Othr", "Id"]))
    }

    /// DK Anlage 3: "Nur die Codes der externen ISO 20022-Code-Liste sind
    /// zulässig." A warning, because ISO adds codes to the list over time.
    fn scheme_code(&mut self, value: &str, person: bool, line: u32) {
        let (party, hint) = if person {
            (t("a person", "einer Person"), person_codes_hint())
        } else {
            (
                t("an organisation", "einer Organisation"),
                organisation_codes_hint(),
            )
        };
        let source = t("ISO external code list", "externe ISO-Codeliste");
        self.repeat_as(
            Group::AccountsParties,
            (Severity::Warning, source),
            line,
            || {
                tr!(
                    "SchmeNm/Cd '{value}' is not a known ISO code for identifying {party}",
                    "SchmeNm/Cd '{value}' ist kein bekannter ISO-Code zur Identifikation {party}"
                )
            },
            hint,
        );
    }

    /// DK Anlage 3, "Zeichensatz": the Latin character set, plus the umlauts,
    /// ß, & * $ % that banks accept. References and IDs: the Latin set only.
    fn characters(&mut self, element: &str, value: &str, is_id: bool, line: u32) {
        let mut bad: Vec<char> = Vec::new();
        for c in value.chars() {
            let ok = c.is_ascii_alphanumeric()
                || " '():?,-+./".contains(c)
                || (!is_id && "ÄÖÜäöüß&*$%".contains(c));
            if !ok && !bad.contains(&c) {
                bad.push(c);
            }
        }
        if bad.is_empty() {
            return;
        }
        let mut list: Vec<String> = bad.iter().take(5).map(|c| format!("{c:?}")).collect();
        if bad.len() > 5 {
            list.push("…".into());
        }
        let list = list.join(", ");
        let (text, hint) = if is_id {
            (
                tr!(
                    "{element} contains characters not allowed in IDs: {list} (DK rules).",
                    "{element} enthält Zeichen, die in IDs nicht erlaubt sind: {list} (DK-Regeln)."
                ),
                id_chars_hint(),
            )
        } else {
            (
                tr!(
                    "{element} contains characters outside the DK character set: {list} (DK rules).",
                    "{element} enthält Zeichen außerhalb des DK-Zeichensatzes: {list} (DK-Regeln)."
                ),
                chars_hint(),
            )
        };
        error(&mut self.out, Group::Characters, line, text, hint);
    }

    /// EPC230-15: references and IDs must not start or end with "/" or contain "//".
    fn slashes(&mut self, element: &str, value: &str, line: u32) {
        if value.starts_with('/') || value.ends_with('/') || value.contains("//") {
            error(
                &mut self.out,
                Group::References,
                line,
                tr!(
                    "{element} '{value}' must not start or end with '/' or contain '//' (DK rules).",
                    "{element} '{value}' darf nicht mit '/' beginnen oder enden und kein '//' enthalten (DK-Regeln)."
                ),
                t(
                    "This EPC rule (EPC230-15) applies to all references and IDs. Banks may reject the file.",
                    "Diese EPC-Regel (EPC230-15) gilt für alle Referenzen und IDs. Banken können die Datei ablehnen.",
                ),
            );
        }
    }

    /// pain.001: no LclInstrm for SEPA credit transfers, only INST for instant
    /// ones. pain.008: CORE or B2B, never both in one file.
    fn local_instrument(&mut self, element: &str, value: &str, line: u32) {
        if self.kind == Kind::CreditTransfer {
            if !(element == "Cd" && value == "INST") {
                error(
                    &mut self.out,
                    Group::PaymentType,
                    line,
                    tr!(
                        "LclInstrm {element} '{value}' is not allowed in a SEPA credit transfer; \
                         only Cd INST (instant payment) is (DK rules).",
                        "LclInstrm {element} '{value}' ist in einer SEPA-Überweisung nicht \
                         erlaubt; nur Cd INST (Echtzeitüberweisung) (DK-Regeln)."
                    ),
                    t(
                        "Leave out LclInstrm for a normal SEPA credit transfer.",
                        "LclInstrm bei einer normalen SEPA-Überweisung weglassen.",
                    ),
                );
            }
            return;
        }
        if element != "Cd" || !matches!(value, "CORE" | "B2B") {
            error(
                &mut self.out,
                Group::PaymentType,
                line,
                tr!(
                    "LclInstrm {element} '{value}' is not allowed; a SEPA direct debit is Cd CORE or B2B (DK rules).",
                    "LclInstrm {element} '{value}' ist nicht erlaubt; eine SEPA-Lastschrift hat Cd CORE oder B2B (DK-Regeln)."
                ),
                t(
                    "Use CORE for SEPA core direct debits and B2B for business-to-business ones.",
                    "CORE für SEPA-Basislastschriften und B2B für SEPA-Firmenlastschriften verwenden.",
                ),
            );
            return;
        }
        match &self.first_type {
            None => self.first_type = Some((value.to_string(), line)),
            Some((first, first_line)) if first != value && !self.mixing_reported => {
                let text = tr!(
                    "LclInstrm {value} is mixed with {first} (line {first_line}); \
                     one pain.008 must not mix CORE and B2B direct debits (DK rules).",
                    "LclInstrm {value} ist mit {first} gemischt (Zeile {first_line}); \
                     eine pain.008 darf CORE- und B2B-Lastschriften nicht mischen (DK-Regeln)."
                );
                self.mixing_reported = true;
                error(
                    &mut self.out,
                    Group::PaymentType,
                    line,
                    text,
                    t(
                        "Put CORE and B2B direct debits in separate files.",
                        "CORE- und B2B-Lastschriften in getrennte Dateien schreiben.",
                    ),
                );
            }
            Some(_) => {}
        }
    }

    /// DK Anlage 3, "Creditor Identifier (CI)": format and MOD 97-10 check digits.
    fn creditor_id(&mut self, ci: &str, line: u32) {
        if creditor_id_is_valid(ci) || !self.bad_creditor_ids.insert(ci.to_string()) {
            return;
        }
        error(
            &mut self.out,
            Group::Creditor,
            line,
            tr!(
                "Creditor identifier '{ci}' has a wrong format or check digits (DK rules).",
                "Gläubiger-ID '{ci}' hat ein falsches Format oder falsche Prüfziffern (DK-Regeln)."
            ),
            t(
                "A CI is the country code, 2 check digits (MOD 97-10 over the national part and \
                 the country code), a 3-character business code of letters or digits (usually \
                 ZZZ) and the national ID, e.g. DE98ZZZ09999999999.",
                "Eine Gläubiger-ID besteht aus dem Ländercode, 2 Prüfziffern (MOD 97-10 über den \
                 nationalen Teil und den Ländercode), einer 3-stelligen Geschäftsbereichskennung \
                 aus Buchstaben oder Ziffern (meist ZZZ) und der nationalen ID, z. B. \
                 DE98ZZZ09999999999.",
            ),
        );
    }

    fn transaction(&mut self, tx: Tx) {
        let direct_debit = self.kind == Kind::DirectDebit;
        let block = &mut self.block;
        match (block.payment_type, tx.payment_type) {
            (true, Some(line)) => block.both_types.add(line),
            (false, None) if direct_debit => block.no_type.add(tx.line),
            _ => {}
        }
        if let (true, Some(line)) = (block.ultimate, tx.ultimate) {
            block.both_ultimates.add(line);
        }
        if let (true, Some(line)) = (block.charge_bearer, tx.charge_bearer) {
            block.both_charges.add(line);
        }
        if !direct_debit {
            return;
        }
        match (block.scheme_id, tx.scheme_id) {
            (true, Some(line)) => block.both_schemes.add(line),
            (false, None) => block.no_scheme.add(tx.line),
            _ => {}
        }
        self.debtor_address(&tx);
    }

    /// DK Anlage 3, Dbtr/PstlAdr: required when the debtor's bank is outside
    /// the EU/EEA. The bank's country is the BIC's, else the IBAN's.
    fn debtor_address(&mut self, tx: &Tx) {
        let country = tx
            .debtor_bic
            .as_deref()
            .and_then(|b| b.get(4..6))
            .or_else(|| tx.debtor_iban.as_deref().and_then(|i| i.get(..2)))
            .map(str::to_ascii_uppercase);
        let Some(country) = country else {
            return;
        };
        if tx.debtor_address || EEA.contains(&country.as_str()) {
            return;
        }
        error(
            &mut self.out,
            Group::AddressesRemittance,
            tx.debtor.unwrap_or(tx.line),
            tr!(
                "Dbtr has no PstlAdr, but the debtor's bank is outside the EU/EEA ({country}) (DK rules).",
                "Dbtr hat keine PstlAdr, die Bank des Zahlers liegt aber außerhalb von EU/EWR ({country}) (DK-Regeln)."
            ),
            t(
                "Direct debits from accounts at banks outside the EU/EEA (e.g. CH, GB) need the \
                 debtor's postal address in Dbtr/PstlAdr.",
                "Lastschriften von Konten bei Banken außerhalb von EU/EWR (z. B. CH, GB) brauchen \
                 die Postadresse des Zahlers in Dbtr/PstlAdr.",
            ),
        );
    }
}

fn is_local_instrument(stack: &[String]) -> bool {
    ends_with(stack, &["PmtTpInf", "LclInstrm", "Cd"])
        || ends_with(stack, &["PmtTpInf", "LclInstrm", "Prtry"])
}

fn is_creditor_id(stack: &[String]) -> bool {
    let tail = ["Id", "PrvtId", "Othr", "Id"];
    stack.len() > tail.len()
        && ends_with(stack, &tail)
        && matches!(
            stack[stack.len() - tail.len() - 1].as_str(),
            "CdtrSchmeId" | "OrgnlCdtrSchmeId"
        )
}

/// SchmeNm/Prtry of a creditor identifier (CdtrSchmeId or OrgnlCdtrSchmeId).
fn is_creditor_scheme_name(stack: &[String]) -> bool {
    let tail = ["Id", "PrvtId", "Othr", "SchmeNm", "Prtry"];
    stack.len() > tail.len()
        && ends_with(stack, &tail)
        && matches!(
            stack[stack.len() - tail.len() - 1].as_str(),
            "CdtrSchmeId" | "OrgnlCdtrSchmeId"
        )
}

enum Amount {
    Decimals,
    Range,
}

/// DK Anlage 3: SEPA amounts have at most 2 decimal places and lie between
/// 0.01 and 999999999.99. Values that aren't plain decimals are left to the XSD.
fn amount_problem(value: &str) -> Option<Amount> {
    let (int, frac) = value.split_once('.').unwrap_or((value, ""));
    let digits = |s: &str| s.bytes().all(|b| b.is_ascii_digit());
    if int.is_empty() && frac.is_empty() || !digits(int) || !digits(frac) {
        return None;
    }
    if frac.len() > 2 {
        return Some(Amount::Decimals);
    }
    let int = int.trim_start_matches('0');
    let zero = int.is_empty() && frac.bytes().all(|b| b == b'0');
    (int.len() > 9 || zero).then_some(Amount::Range)
}

/// ISO 11649 creditor reference: RF, 2 check digits, 1 to 21 letters or
/// digits, with the same MOD 97-10 check as an IBAN.
fn rf_reference_is_valid(reference: &str) -> bool {
    let r = reference.as_bytes();
    (5..=25).contains(&r.len())
        && r[2..4].iter().all(u8::is_ascii_digit)
        && r.iter().all(u8::is_ascii_alphanumeric)
        && iban_is_valid(&reference.to_ascii_uppercase())
}

/// Creditor identifier: country code, 2 check digits, 3 alphanumeric business
/// code characters (not part of the check), then the national ID. The check
/// digits are those of an IBAN over the national ID's letters and digits.
fn creditor_id_is_valid(ci: &str) -> bool {
    let b = ci.as_bytes();
    if !(8..=35).contains(&b.len()) || !ci.is_ascii() {
        return false;
    }
    if !b[..2].iter().all(u8::is_ascii_alphabetic)
        || !b[2..4].iter().all(u8::is_ascii_digit)
        || !b[4..7].iter().all(u8::is_ascii_alphanumeric)
    {
        return false;
    }
    let national: String = ci[7..]
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .collect();
    !national.is_empty() && iban_is_valid(&format!("{}{national}", &ci[..4]))
}

/// The offending transactions of a payment block, each reported at its line.
#[derive(Default)]
struct Tally {
    lines: Vec<u32>,
}

impl Tally {
    fn add(&mut self, line: u32) {
        self.lines.push(line);
    }

    fn report(self, out: &mut Findings, text: &str, hint: &str) {
        for line in self.lines {
            error(
                out,
                Group::PaymentType,
                line,
                tr!("{text} (DK rules).", "{text} (DK-Regeln)."),
                hint,
            );
        }
    }
}

/// One <PmtInf>: what it gives for all its transactions, and the findings.
#[derive(Default)]
struct Block {
    payment_type: bool,
    scheme_id: bool,
    /// UltmtDbtr (pain.001) or UltmtCdtr (pain.008) in PmtInf.
    ultimate: bool,
    charge_bearer: bool,
    both_types: Tally,
    no_type: Tally,
    both_schemes: Tally,
    no_scheme: Tally,
    both_ultimates: Tally,
    both_charges: Tally,
}

impl Block {
    /// DK Anlage 3: PmtTpInf (pain.001, pain.008) and CdtrSchmeId (pain.008)
    /// either in PmtInf or in the transaction, not on both levels. The same
    /// holds for the ultimate debtor (pain.001) or creditor (pain.008) and
    /// for ChrgBr.
    fn finish(self, out: &mut Findings, ultimate: &str) {
        let both = |element: &str| {
            tr!(
                "{element} is given both in PmtInf and in the transaction",
                "{element} steht sowohl in PmtInf als auch in der Transaktion"
            )
        };
        self.both_ultimates.report(
            out,
            &both(ultimate),
            t(
                "Give it once in PmtInf for all transactions or in each transaction, not on both levels.",
                "Einmal in PmtInf für alle Transaktionen oder in jeder Transaktion angeben, nicht auf beiden Ebenen.",
            ),
        );
        self.both_charges.report(
            out,
            &both("ChrgBr"),
            t(
                "Give ChrgBr (SLEV) once in PmtInf (recommended) or in each transaction, not on both levels.",
                "ChrgBr (SLEV) einmal in PmtInf (empfohlen) oder in jeder Transaktion angeben, nicht auf beiden Ebenen.",
            ),
        );
        self.both_types.report(
            out,
            &both("PmtTpInf"),
            t(
                "Give PmtTpInf once in PmtInf (recommended) or in each transaction, not on both levels.",
                "PmtTpInf einmal in PmtInf (empfohlen) oder in jeder Transaktion angeben, nicht auf beiden Ebenen.",
            ),
        );
        self.no_type.report(
            out,
            t(
                "PmtTpInf is missing: give it in PmtInf or in the transaction",
                "PmtTpInf fehlt: in PmtInf oder in der Transaktion angeben",
            ),
            t(
                "A direct debit needs PmtTpInf (service level, CORE/B2B, sequence type) in \
                 PmtInf or in each transaction.",
                "Eine Lastschrift braucht PmtTpInf (Service Level, CORE/B2B, Sequenztyp) in \
                 PmtInf oder in jeder Transaktion.",
            ),
        );
        self.both_schemes.report(
            out,
            &both("CdtrSchmeId"),
            t(
                "Give the creditor identifier once in PmtInf or in each transaction's DrctDbtTx, \
                 not on both levels.",
                "Die Gläubiger-ID einmal in PmtInf oder im DrctDbtTx jeder Transaktion angeben, \
                 nicht auf beiden Ebenen.",
            ),
        );
        self.no_scheme.report(
            out,
            t(
                "CdtrSchmeId is missing: give it in PmtInf or in the transaction's DrctDbtTx",
                "CdtrSchmeId fehlt: in PmtInf oder im DrctDbtTx der Transaktion angeben",
            ),
            t(
                "Every direct debit needs the creditor identifier (CI), in PmtInf or in each \
                 transaction's DrctDbtTx.",
                "Jede Lastschrift braucht die Gläubiger-ID (CI), in PmtInf oder im DrctDbtTx \
                 jeder Transaktion.",
            ),
        );
    }
}

/// One <CdtTrfTxInf> or <DrctDbtTxInf>.
#[derive(Default)]
struct Tx {
    line: u32,
    payment_type: Option<u32>,
    scheme_id: Option<u32>,
    debtor: Option<u32>,
    debtor_address: bool,
    debtor_bic: Option<String>,
    debtor_iban: Option<String>,
    ultimate: Option<u32>,
    charge_bearer: Option<u32>,
}

/// One <RmtInf>: the lines of its Ustrd and Strd elements.
#[derive(Default)]
struct Remittance {
    unstructured: Vec<u32>,
    structured: Vec<u32>,
}

/// One <Strd>: its line and the length of its content with the inner tags.
struct Structured {
    line: u32,
    length: usize,
}

/// One <PstlAdr> of a party.
#[derive(Default)]
struct Address {
    owner: String,
    line: u32,
    town: bool,
    country: bool,
    lines: u32,
}

/// One <FinInstnId> of a debtor's or creditor's bank.
#[derive(Default)]
struct Bank {
    /// DbtrAgt, CdtrAgt or OrgnlDbtrAgt.
    agent: String,
    line: u32,
    bic: bool,
    other: bool,
}

/// One <OrgId> or <PrvtId> of a party.
#[derive(Default)]
struct PartyId {
    owner: String,
    private: bool,
    line: u32,
    /// AnyBIC (BICOrBEI), LEI or DtAndPlcOfBirth, as found.
    kinds: Vec<String>,
    others: u32,
}

/// One <MndtRltdInf>.
#[derive(Default)]
struct Mandate {
    /// Line of <AmdmntInd>true</AmdmntInd>.
    amendment: Option<u32>,
    details: bool,
}

impl Mandate {
    /// DK Anlage 3: AmdmntInfDtls is required if AmdmntInd is true.
    fn finish(self, out: &mut Findings) {
        if let (Some(line), false) = (self.amendment, self.details) {
            error(
                out,
                Group::Creditor,
                line,
                t(
                    "AmdmntInd is true, but AmdmntInfDtls is missing (DK rules).",
                    "AmdmntInd ist true, aber AmdmntInfDtls fehlt (DK-Regeln).",
                )
                .into(),
                t(
                    "Say in AmdmntInfDtls what changed (e.g. OrgnlMndtId, or SMNDA in \
                     OrgnlDbtrAcct for a new debtor account), or set AmdmntInd to false.",
                    "In AmdmntInfDtls angeben, was sich geändert hat (z. B. OrgnlMndtId oder \
                     SMNDA in OrgnlDbtrAcct bei neuem Konto des Zahlers), oder AmdmntInd auf \
                     false setzen.",
                ),
            );
        }
    }
}

/// One <AmdmntInfDtls> block of a direct debit mandate.
#[derive(Default)]
struct Amendment {
    debtor_account: bool,
    smnda: bool,
    debtor_agent: Option<u32>,
}

impl Amendment {
    fn start(&mut self, name: &str, stack: &[String], line: u32) {
        if stack.last().map(String::as_str) != Some("AmdmntInfDtls") {
            return;
        }
        match name {
            "OrgnlDbtrAcct" => self.debtor_account = true,
            "OrgnlDbtrAgt" => self.debtor_agent = Some(line),
            _ => {}
        }
    }

    fn text(&mut self, stack: &[String], value: &str) {
        if ends_with(stack, &["OrgnlDbtrAcct", "Id", "Othr", "Id"]) && value.trim() == "SMNDA" {
            self.smnda = true;
        }
    }

    /// DK Anlage 3 V3.9, AmendmentInformationDetails: OrgnlDbtrAgt may only be
    /// given if OrgnlDbtrAcct isn't SMNDA, and an old IBAN in OrgnlDbtrAcct is
    /// only allowed when the debtor's bank stayed the same.
    fn finish(self, out: &mut Findings) {
        let (true, Some(line)) = (self.debtor_account, self.debtor_agent) else {
            return;
        };
        let text = if self.smnda {
            t(
                "AmdmntInfDtls: OrgnlDbtrAgt must not be filled when OrgnlDbtrAcct is SMNDA (DK rules).",
                "AmdmntInfDtls: OrgnlDbtrAgt darf nicht gefüllt sein, wenn OrgnlDbtrAcct SMNDA ist (DK-Regeln).",
            )
        } else {
            t(
                "AmdmntInfDtls: OrgnlDbtrAcct and OrgnlDbtrAgt must not both be filled (DK rules).",
                "AmdmntInfDtls: OrgnlDbtrAcct und OrgnlDbtrAgt dürfen nicht beide gefüllt sein (DK-Regeln).",
            )
        };
        error(
            out,
            Group::Creditor,
            line,
            text.into(),
            t(
                "For a new debtor account, put only SMNDA in OrgnlDbtrAcct and leave out \
                 OrgnlDbtrAgt. The schema accepts both, but banks following the DK rules reject \
                 the file.",
                "Bei neuem Konto des Zahlers nur SMNDA in OrgnlDbtrAcct schreiben und \
                 OrgnlDbtrAgt weglassen. Das Schema akzeptiert beides, Banken nach den DK-Regeln \
                 lehnen die Datei aber ab.",
            ),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A formatted SEPA direct debit (pain.008.001.08) that follows the DK rules.
    const DD: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<Document xmlns="urn:iso:std:iso:20022:tech:xsd:pain.008.001.08">
  <CstmrDrctDbtInitn>
    <GrpHdr>
      <MsgId>MSG-1</MsgId>
    </GrpHdr>
    <PmtInf>
      <PmtInfId>PMT-1</PmtInfId>
      <PmtTpInf>
        <SvcLvl>
          <Cd>SEPA</Cd>
        </SvcLvl>
        <LclInstrm>
          <Cd>CORE</Cd>
        </LclInstrm>
        <SeqTp>RCUR</SeqTp>
      </PmtTpInf>
      <CdtrAcct>
        <Id>
          <IBAN>DE89370400440532013000</IBAN>
        </Id>
      </CdtrAcct>
      <CdtrSchmeId>
        <Id>
          <PrvtId>
            <Othr>
              <Id>DE98ZZZ09999999999</Id>
              <SchmeNm>
                <Prtry>SEPA</Prtry>
              </SchmeNm>
            </Othr>
          </PrvtId>
        </Id>
      </CdtrSchmeId>
      <DrctDbtTxInf>
        <PmtId>
          <EndToEndId>E2E-1</EndToEndId>
        </PmtId>
        <DrctDbtTx>
          <MndtRltdInf>
            <MndtId>M-1</MndtId>
            <DtOfSgntr>2024-01-15</DtOfSgntr>
          </MndtRltdInf>
        </DrctDbtTx>
        <DbtrAgt>
          <FinInstnId>
            <BICFI>COBADEFFXXX</BICFI>
          </FinInstnId>
        </DbtrAgt>
        <Dbtr>
          <Nm>Müller &amp; Söhne *$%</Nm>
        </Dbtr>
        <DbtrAcct>
          <Id>
            <IBAN>DE02120300000000202051</IBAN>
          </Id>
        </DbtrAcct>
      </DrctDbtTxInf>
    </PmtInf>
  </CstmrDrctDbtInitn>
</Document>
"#;

    /// A formatted SEPA credit transfer (pain.001.001.09) that follows the DK rules.
    const CT: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<Document xmlns="urn:iso:std:iso:20022:tech:xsd:pain.001.001.09">
  <CstmrCdtTrfInitn>
    <GrpHdr>
      <MsgId>MSG-1</MsgId>
    </GrpHdr>
    <PmtInf>
      <PmtInfId>PMT-1</PmtInfId>
      <PmtTpInf>
        <SvcLvl>
          <Cd>SEPA</Cd>
        </SvcLvl>
      </PmtTpInf>
      <DbtrAcct>
        <Id>
          <IBAN>DE89370400440532013000</IBAN>
        </Id>
      </DbtrAcct>
      <ChrgBr>SLEV</ChrgBr>
      <CdtTrfTxInf>
        <PmtId>
          <EndToEndId>E2E-1</EndToEndId>
        </PmtId>
        <Amt>
          <InstdAmt Ccy="EUR">10.00</InstdAmt>
        </Amt>
        <Cdtr>
          <Nm>Müller &amp; Söhne</Nm>
        </Cdtr>
        <RmtInf>
          <Ustrd>Invoice 1/2026 (paid: 50%)</Ustrd>
        </RmtInf>
      </CdtTrfTxInf>
    </PmtInf>
  </CstmrCdtTrfInitn>
</Document>
"#;

    const DD_TYPE: &str = "      <PmtTpInf>
        <SvcLvl>
          <Cd>SEPA</Cd>
        </SvcLvl>
        <LclInstrm>
          <Cd>CORE</Cd>
        </LclInstrm>
        <SeqTp>RCUR</SeqTp>
      </PmtTpInf>
";
    const DD_SCHEME: &str = "      <CdtrSchmeId>
        <Id>
          <PrvtId>
            <Othr>
              <Id>DE98ZZZ09999999999</Id>
              <SchmeNm>
                <Prtry>SEPA</Prtry>
              </SchmeNm>
            </Othr>
          </PrvtId>
        </Id>
      </CdtrSchmeId>
";
    const DEBTOR_NAME: &str = "          <Nm>Müller &amp; Söhne *$%</Nm>\n";

    fn line_of(xml: &str, needle: &str) -> u32 {
        xml.lines().position(|l| l.contains(needle)).unwrap() as u32 + 1
    }

    fn last_line_of(xml: &str, needle: &str) -> u32 {
        let lines: Vec<&str> = xml.lines().collect();
        lines.iter().rposition(|l| l.contains(needle)).unwrap() as u32 + 1
    }

    /// Copies the block that starts with `open` (an indented start tag) and puts
    /// the copy, changed by `change`, right after it.
    fn duplicate(xml: &str, open: &str, change: impl Fn(&str) -> String) -> String {
        let close = format!("{}\n", open.replacen('<', "</", 1));
        let start = xml.find(open).unwrap();
        let end = xml[start..].find(&close).unwrap() + start + close.len();
        format!("{}{}{}", &xml[..end], change(&xml[start..end]), &xml[end..])
    }

    fn two_transactions(xml: &str) -> String {
        duplicate(xml, "      <DrctDbtTxInf>", |tx| {
            tx.replace("E2E-1", "E2E-2")
        })
    }

    fn errors(xml: &str) -> Vec<Message> {
        let out = check(xml);
        assert!(out.iter().all(|m| m.severity == Severity::Error), "{out:?}");
        assert!(out.iter().all(|m| m.hint.is_some()), "{out:?}");
        out
    }

    /// One finding, on `line`, whose text contains `needle`.
    fn assert_one(xml: &str, line: u32, needle: &str) {
        let out = errors(xml);
        assert_eq!(out.len(), 1, "{out:?}");
        assert_eq!(out[0].line, Some(line), "{out:?}");
        assert!(out[0].text.contains(needle), "{}", out[0].text);
    }

    /// One finding per line in `lines`, each containing `needle`.
    fn assert_each(xml: &str, lines: &[u32], needle: &str) {
        let out = errors(xml);
        let found: Vec<Option<u32>> = out.iter().map(|m| m.line).collect();
        let expected: Vec<Option<u32>> = lines.iter().copied().map(Some).collect();
        assert_eq!(found, expected, "{out:?}");
        for m in &out {
            assert!(m.text.contains(needle), "{}", m.text);
            assert!(!m.text.contains("more"), "{}", m.text);
        }
    }

    #[test]
    fn files_that_follow_the_rules_have_no_findings() {
        assert_eq!(check(DD), vec![]);
        assert_eq!(check(CT), vec![]);
        assert_eq!(check(&two_transactions(DD)), vec![]);
    }

    #[test]
    fn swiss_foreign_urgent_and_other_files_are_skipped() {
        let bad = |xml: &str| xml.replace("Invoice 1/2026", "Invoice_1");
        assert_eq!(check(&bad(CT)).len(), 1);
        let swiss = bad(CT).replace("DE89370400440532013000", "CH9300762011623852957");
        assert_eq!(check(&swiss), vec![]);
        assert_eq!(
            check(&bad(CT).replace("Ccy=\"EUR\"", "Ccy=\"USD\"")),
            vec![]
        );
        assert_eq!(check(&bad(CT).replace("SLEV", "SHAR")), vec![]);
        let camt = bad(CT).replace("pain.001.001.09", "camt.053.001.08");
        assert_eq!(check(&camt), vec![]);
    }

    #[test]
    fn characters_outside_the_dk_set_are_errors() {
        let xml = CT.replace("Invoice 1/2026", "Café_Bar @home");
        assert_one(&xml, line_of(&xml, "<Ustrd>"), "'é', '_', '@'");
    }

    #[test]
    fn ids_allow_no_umlauts_or_ampersands() {
        let xml = DD.replace("E2E-1", "E2E-Ä&amp;");
        assert_one(&xml, line_of(&xml, "<EndToEndId>"), "EndToEndId");
        assert!(errors(&xml)[0].text.contains("'Ä', '&'"));
    }

    #[test]
    fn namespace_prefixes_are_one_error() {
        let xml = DD
            .replace("</", "\u{0}")
            .replace('<', "<p:")
            .replace('\u{0}', "</p:")
            .replace("<p:?xml", "<?xml")
            .replace("xmlns=", "xmlns:p=");
        assert_one(&xml, 2, "<p:Document> has a namespace prefix");
    }

    #[test]
    fn ids_must_not_start_or_end_with_a_slash_or_contain_two() {
        for id in ["/E2E", "E2E/", "E2E//1"] {
            let xml = DD.replace("E2E-1", id);
            assert_one(&xml, line_of(&xml, "<EndToEndId>"), &format!("'{id}'"));
        }
        assert_eq!(check(&DD.replace("E2E-1", "E2E/1")), vec![]);
        let xml = DD.replace("MSG-1", "MSG/");
        assert_one(&xml, line_of(&xml, "<MsgId>"), "MsgId");
    }

    #[test]
    fn credit_transfers_take_no_local_instrument_but_inst() {
        let with = |li: &str| {
            CT.replace(
                "        </SvcLvl>\n",
                &format!("        </SvcLvl>\n        <LclInstrm>\n          {li}\n        </LclInstrm>\n"),
            )
        };
        assert_eq!(check(&with("<Cd>INST</Cd>")), vec![]);
        let xml = with("<Prtry>XYZ</Prtry>");
        assert_one(&xml, line_of(&xml, "<Prtry>"), "'XYZ'");
        let xml = with("<Cd>CORE</Cd>");
        assert_one(&xml, line_of(&xml, "<Cd>CORE"), "'CORE'");
    }

    #[test]
    fn direct_debits_must_not_mix_core_and_b2b() {
        let xml = duplicate(DD, "    <PmtInf>", |b| b.replace("CORE", "B2B"));
        assert_one(&xml, line_of(&xml, "<Cd>B2B"), "mixed with CORE");
        let xml = DD.replace("CORE", "COR1");
        assert_one(&xml, line_of(&xml, "<Cd>COR1"), "'COR1'");
    }

    #[test]
    fn direct_debits_are_sepa() {
        let xml = DD.replace("<Cd>SEPA</Cd>", "<Cd>NURG</Cd>");
        assert_one(&xml, line_of(&xml, "<Cd>NURG"), "'NURG'");
    }

    #[test]
    fn payment_type_is_on_exactly_one_level() {
        let in_tx = |xml: &str| {
            xml.replace(
                "        </PmtId>\n",
                &format!("        </PmtId>\n{DD_TYPE}"),
            )
        };
        // Transaction level only: fine.
        assert_eq!(check(&in_tx(&DD.replace(DD_TYPE, ""))), vec![]);
        // Both levels: at the transaction's PmtTpInf.
        let xml = in_tx(DD);
        assert_one(
            &xml,
            last_line_of(&xml, "<PmtTpInf>"),
            "both in PmtInf and in the transaction",
        );
        // Neither: at each transaction.
        let xml = two_transactions(&DD.replace(DD_TYPE, ""));
        assert_each(
            &xml,
            &[
                line_of(&xml, "<DrctDbtTxInf>"),
                last_line_of(&xml, "<DrctDbtTxInf>"),
            ],
            "PmtTpInf is missing",
        );
        // Credit transfers may leave it out, but not give it twice.
        let ct_type = "      <PmtTpInf>\n        <SvcLvl>\n          <Cd>SEPA</Cd>\n        </SvcLvl>\n      </PmtTpInf>\n";
        assert_eq!(check(&CT.replace(ct_type, "")), vec![]);
        let xml = CT.replace(
            "        </PmtId>\n",
            &format!("        </PmtId>\n{ct_type}"),
        );
        assert_one(&xml, last_line_of(&xml, "<PmtTpInf>"), "both in PmtInf");
    }

    #[test]
    fn creditor_identifier_is_on_exactly_one_level() {
        let in_tx = |xml: &str| {
            xml.replace(
                "          </MndtRltdInf>\n",
                &format!("          </MndtRltdInf>\n{DD_SCHEME}"),
            )
        };
        assert_eq!(check(&in_tx(&DD.replace(DD_SCHEME, ""))), vec![]);
        let xml = in_tx(DD);
        assert_one(
            &xml,
            last_line_of(&xml, "<CdtrSchmeId>"),
            "CdtrSchmeId is given both",
        );
        let xml = DD.replace(DD_SCHEME, "");
        assert_one(
            &xml,
            line_of(&xml, "<DrctDbtTxInf>"),
            "CdtrSchmeId is missing",
        );
    }

    #[test]
    fn creditor_identifiers_are_checked() {
        assert!(creditor_id_is_valid("DE98ZZZ09999999999"));
        assert!(creditor_id_is_valid("DE98ABC09999999999")); // business code isn't checked
        assert!(!creditor_id_is_valid("DE99ZZZ09999999999"));
        assert!(!creditor_id_is_valid("DE98Z_Z09999999999"));
        assert!(!creditor_id_is_valid("DE98ZZZ"));
        let xml = DD.replace("DE98ZZZ09999999999", "DE99ZZZ09999999999");
        assert_one(&xml, line_of(&xml, "DE99ZZZ"), "'DE99ZZZ09999999999'");
        // The same wrong CI in every transaction is reported once.
        let xml = DD.replace(DD_SCHEME, "").replace(
            "          </MndtRltdInf>\n",
            &format!(
                "          </MndtRltdInf>\n{}",
                DD_SCHEME.replace("DE98", "DE99")
            ),
        );
        assert_one(&two_transactions(&xml), line_of(&xml, "DE99ZZZ"), "DE99ZZZ");
    }

    #[test]
    fn amendment_indicator_needs_details() {
        let with = |v: &str| {
            DD.replace(
                "            <DtOfSgntr>2024-01-15</DtOfSgntr>\n",
                &format!("            <DtOfSgntr>2024-01-15</DtOfSgntr>\n            <AmdmntInd>{v}</AmdmntInd>\n"),
            )
        };
        assert_eq!(check(&with("false")), vec![]);
        let xml = with("true");
        assert_one(
            &xml,
            line_of(&xml, "<AmdmntInd>"),
            "AmdmntInfDtls is missing",
        );
    }

    #[test]
    fn debtors_outside_the_eea_need_an_address() {
        let swiss_bank = DD.replace("COBADEFFXXX", "UBSWCHZH80A");
        assert_one(&swiss_bank, line_of(&swiss_bank, "<Dbtr>"), "(CH)");
        let address = "          <PstlAdr>\n            <TwnNm>Zürich</TwnNm>\n            <Ctry>CH</Ctry>\n          </PstlAdr>\n";
        let with_address = swiss_bank.replace(DEBTOR_NAME, &format!("{DEBTOR_NAME}{address}"));
        assert_eq!(check(&with_address), vec![]);
        let xml = DD.replace("COBADEFFXXX", "BARCGB22");
        assert_one(&xml, line_of(&xml, "<Dbtr>"), "(GB)");
        // Without a BIC, the debtor's IBAN tells the country.
        let xml = DD
            .replace(
                "<BICFI>COBADEFFXXX</BICFI>",
                "<Othr><Id>NOTPROVIDED</Id></Othr>",
            )
            .replace("DE02120300000000202051", "CH9300762011623852957");
        assert_one(&xml, line_of(&xml, "<Dbtr>"), "(CH)");
    }

    const CREDITOR_NAME: &str = "          <Nm>Müller &amp; Söhne</Nm>\n";

    /// CT with `extra` right after the creditor's name.
    fn creditor(extra: &str) -> String {
        CT.replace(CREDITOR_NAME, &format!("{CREDITOR_NAME}{extra}"))
    }

    /// CT with `rmt` as the content of RmtInf.
    fn remittance(rmt: &str) -> String {
        CT.replace("          <Ustrd>Invoice 1/2026 (paid: 50%)</Ustrd>\n", rmt)
    }

    #[test]
    fn names_have_at_most_70_characters() {
        let name = |n: usize| format!("          <Nm>{}</Nm>\n", "A".repeat(n));
        assert_eq!(check(&CT.replace(CREDITOR_NAME, &name(70))), vec![]);
        let xml = CT.replace(CREDITOR_NAME, &name(71));
        assert_one(&xml, line_of(&xml, "<Nm>"), "Cdtr/Nm has 71 characters");
        // Repeated: each at its own line.
        let xml = duplicate(&xml, "      <CdtTrfTxInf>", |t| t.replace("E2E-1", "E2E-2"));
        assert_each(
            &xml,
            &[line_of(&xml, "<Nm>A"), last_line_of(&xml, "<Nm>A")],
            "Cdtr/Nm has 71 characters",
        );
        // Only party names count: a bank's name is not allowed at all.
        let agent = "        <CdtrAgt>\n          <FinInstnId>\n            <Nm>".to_string()
            + &"B".repeat(100)
            + "</Nm>\n          </FinInstnId>\n        </CdtrAgt>\n";
        let xml = CT.replace("        <Cdtr>\n", &format!("{agent}        <Cdtr>\n"));
        assert_one(
            &xml,
            line_of(&xml, "<Nm>B"),
            "CdtrAgt/FinInstnId contains Nm",
        );
    }

    #[test]
    fn amounts_have_2_decimals_and_sepa_limits() {
        let amount = |a: &str| CT.replace(">10.00<", &format!(">{a}<"));
        for ok in ["0.01", "10", "10.5", "999999999.99"] {
            assert_eq!(check(&amount(ok)), vec![], "{ok}");
        }
        let xml = amount("10.001");
        assert_one(
            &xml,
            line_of(&xml, "<InstdAmt"),
            "more than 2 decimal places",
        );
        for bad in ["0.00", "0", "1000000000.00"] {
            let xml = amount(bad);
            assert_one(
                &xml,
                line_of(&xml, "<InstdAmt"),
                "outside 0.01 to 999999999.99",
            );
        }
    }

    #[test]
    fn direct_debits_are_in_euro() {
        let xml = DD.replace(
            "        </DrctDbtTx>\n",
            "        </DrctDbtTx>\n        <InstdAmt Ccy=\"USD\">10.00</InstdAmt>\n",
        );
        assert_one(&xml, line_of(&xml, "<InstdAmt"), "in USD");
        assert_eq!(check(&xml.replace("USD", "EUR")), vec![]);
    }

    #[test]
    fn addresses_have_town_and_country_from_iso_2019_on() {
        let address = |inner: &str| {
            creditor(&format!(
                "          <PstlAdr>\n{inner}          </PstlAdr>\n"
            ))
        };
        let town = "            <TwnNm>Berlin</TwnNm>\n";
        let country = "            <Ctry>DE</Ctry>\n";
        let line = "            <AdrLine>Hauptstr. 1</AdrLine>\n";
        assert_eq!(
            check(&address(&format!("{town}{country}{line}{line}"))),
            vec![]
        );
        let xml = address(&format!("{line}{line}"));
        assert_one(
            &xml,
            line_of(&xml, "<PstlAdr>"),
            "Cdtr/PstlAdr has no TwnNm and Ctry",
        );
        let xml = address(country);
        assert_one(&xml, line_of(&xml, "<PstlAdr>"), "has no TwnNm");
        let xml = address(&format!("{town}{country}{line}{line}{line}"));
        assert_one(&xml, line_of(&xml, "<PstlAdr>"), "3 AdrLine");
        // Older versions allow unstructured addresses.
        let old = address(&format!("{line}{line}")).replace("pain.001.001.09", "pain.001.001.03");
        assert_eq!(check(&old), vec![]);
    }

    #[test]
    fn remittance_is_one_ustrd_or_one_strd() {
        let ustrd = "          <Ustrd>Invoice 1</Ustrd>\n";
        let strd = "          <Strd>\n            <CdtrRefInf>\n              <Tp>\n                <CdOrPrtry>\n                  <Cd>SCOR</Cd>\n                </CdOrPrtry>\n              </Tp>\n              <Ref>RF18539007547034</Ref>\n            </CdtrRefInf>\n          </Strd>\n";
        assert_eq!(check(&remittance(strd)), vec![]);
        let xml = remittance(&format!("{ustrd}{ustrd}"));
        assert_one(&xml, last_line_of(&xml, "<Ustrd>"), "more than one Ustrd");
        let xml = remittance(&format!("{strd}{strd}"));
        assert_one(&xml, last_line_of(&xml, "<Strd>"), "more than one Strd");
        let xml = remittance(&format!("{ustrd}{strd}"));
        assert_one(&xml, line_of(&xml, "<Strd>"), "both Ustrd and Strd");
        // Only the creditor reference, of type SCOR.
        let xml = remittance(&strd.replace("SCOR", "RADM"));
        assert_one(&xml, line_of(&xml, "RADM"), "'RADM'");
        let other = "            <RfrdDocInf>\n            </RfrdDocInf>\n";
        let xml = remittance(&strd.replace(
            "          </Strd>\n",
            &format!("{other}          </Strd>\n"),
        ));
        assert_one(
            &xml,
            line_of(&xml, "<RfrdDocInf>"),
            "Strd contains RfrdDocInf",
        );
        // At most 140 characters inside <Strd>, tags included.
        // The inner tags take 81 characters with SCOR, so 59 are left for the reference.
        let xml = remittance(&strd.replace("RF18539007547034", &"X".repeat(59)));
        assert_eq!(check(&xml), vec![], "exactly 140");
        let xml = remittance(&strd.replace("RF18539007547034", &"X".repeat(60)));
        assert_one(
            &xml,
            line_of(&xml, "<Strd>"),
            "141 characters long with its tags",
        );
    }

    #[test]
    fn rf_references_with_wrong_check_digits_are_warnings() {
        assert!(rf_reference_is_valid("RF18539007547034"));
        assert!(rf_reference_is_valid("rf18539007547034"));
        assert!(!rf_reference_is_valid("RF19539007547034"));
        assert!(!rf_reference_is_valid("RF18"));
        let strd = "          <Strd>\n            <CdtrRefInf>\n              <Ref>RF19539007547034</Ref>\n            </CdtrRefInf>\n          </Strd>\n";
        let xml = remittance(strd);
        let out = check(&xml);
        assert_eq!(out.len(), 1, "{out:?}");
        assert_eq!(out[0].severity, Severity::Warning);
        assert_eq!(out[0].line, Some(line_of(&xml, "<Ref>")));
        assert!(out[0].text.contains("(ISO 11649)"), "{}", out[0].text);
        // Other references aren't RF references.
        assert_eq!(check(&remittance(&strd.replace("RF19", "AB19"))), vec![]);
        // Non-ASCII references don't panic (byte 2 inside a character).
        for r in ["Müller-Rechnung", "Aß123", "ü"] {
            let xml = remittance(&strd.replace("RF19539007547034", r));
            assert!(
                check(&xml).iter().all(|m| !m.text.contains("RF check")),
                "{r}"
            );
        }
    }

    #[test]
    fn ultimate_parties_and_charge_bearer_are_on_one_level() {
        let ultimate =
            "        <UltmtDbtr>\n          <Nm>Tochter GmbH</Nm>\n        </UltmtDbtr>\n";
        let in_block = CT.replace(
            "      <ChrgBr>SLEV</ChrgBr>\n",
            &format!(
                "      <ChrgBr>SLEV</ChrgBr>\n{}",
                ultimate.replacen("  ", "", 3)
            ),
        );
        assert_eq!(check(&in_block), vec![]);
        let xml = in_block.replace("        <Cdtr>\n", &format!("{ultimate}        <Cdtr>\n"));
        assert_one(
            &xml,
            last_line_of(&xml, "<UltmtDbtr>"),
            "UltmtDbtr is given both",
        );
        let xml = CT.replace(
            "        <Cdtr>\n",
            "        <ChrgBr>SLEV</ChrgBr>\n        <Cdtr>\n",
        );
        assert_one(&xml, last_line_of(&xml, "<ChrgBr>"), "ChrgBr is given both");
        // Direct debits: UltmtCdtr.
        let xml = DD
            .replace(
                "      <CdtrSchmeId>\n",
                "      <UltmtCdtr>\n        <Nm>X</Nm>\n      </UltmtCdtr>\n      <CdtrSchmeId>\n",
            )
            .replace(
                "        <DbtrAgt>\n",
                "        <UltmtCdtr>\n          <Nm>Y</Nm>\n        </UltmtCdtr>\n        <DbtrAgt>\n",
            );
        assert_one(
            &xml,
            last_line_of(&xml, "<UltmtCdtr>"),
            "UltmtCdtr is given both",
        );
    }

    #[test]
    fn direct_debits_charge_slev_only() {
        let with = |c: &str| {
            DD.replace(
                "      <CdtrSchmeId>\n",
                &format!("      <ChrgBr>{c}</ChrgBr>\n      <CdtrSchmeId>\n"),
            )
        };
        assert_eq!(check(&with("SLEV")), vec![]);
        let xml = with("SHAR");
        assert_one(&xml, line_of(&xml, "<ChrgBr>"), "'SHAR'");
    }

    #[test]
    fn creditor_identifier_scheme_is_sepa() {
        let xml = DD.replace("<Prtry>SEPA</Prtry>", "<Prtry>CORE</Prtry>");
        assert_one(&xml, line_of(&xml, "<Prtry>CORE"), "'CORE' must be SEPA");
    }

    const OTHER_ACCOUNT: &str = "<Othr>\n              <Id>202051</Id>\n            </Othr>";

    #[test]
    fn accounts_are_ibans() {
        let xml = DD.replace("<IBAN>DE02120300000000202051</IBAN>", OTHER_ACCOUNT);
        assert_one(
            &xml,
            line_of(&xml, "<Id>202051") - 1,
            "DbtrAcct is given as Othr",
        );
        let xml = DD.replace("<IBAN>DE89370400440532013000</IBAN>", OTHER_ACCOUNT);
        assert_one(
            &xml,
            line_of(&xml, "<Id>202051") - 1,
            "CdtrAcct is given as Othr",
        );
        let xml = CT.replace("<IBAN>DE89370400440532013000</IBAN>", OTHER_ACCOUNT);
        assert_one(
            &xml,
            line_of(&xml, "<Id>202051") - 1,
            "DbtrAcct is given as Othr",
        );
        // SMNDA in the mandate's old account is not an account of the payment.
        assert_eq!(check(&pain008(SMNDA_ACCT)), vec![]);
    }

    fn agent(name: &str, id: &str) -> String {
        format!(
            "        <{name}>\n          <FinInstnId>\n{id}          </FinInstnId>\n        </{name}>\n"
        )
    }

    fn other_agent(id: &str) -> String {
        format!("            <Othr>\n              <Id>{id}</Id>\n            </Othr>\n")
    }

    #[test]
    fn banks_without_a_bic_are_notprovided() {
        let bic = "            <BICFI>COBADEFFXXX</BICFI>\n";
        let debtor_agent = |id: &str| DD.replace(bic, &other_agent(id));
        assert_eq!(check(&debtor_agent("NOTPROVIDED")), vec![]);
        let xml = debtor_agent("37040044");
        assert_one(
            &xml,
            line_of(&xml, "<Id>37040044"),
            "DbtrAgt is identified by Othr/Id '37040044'",
        );
        // The creditor's bank of a direct debit follows the same rule.
        let before = "      <CdtrSchmeId>\n";
        let creditor_agent = |id: &str| {
            let agent = agent("CdtrAgt", &other_agent(id));
            DD.replace(before, &format!("{agent}{before}"))
        };
        assert_eq!(check(&creditor_agent("NOTPROVIDED")), vec![]);
        let xml = creditor_agent("BANK-1");
        assert_one(&xml, line_of(&xml, "<Id>BANK-1"), "CdtrAgt is identified");
        // Older versions call the BIC element BIC; the rule is the same.
        let old = debtor_agent("37040044").replace("pain.008.001.08", "pain.008.001.02");
        assert_one(&old, line_of(&old, "<Id>37040044"), "only NOTPROVIDED");
    }

    #[test]
    fn the_creditors_bank_of_a_credit_transfer_is_a_bic() {
        let before = "        <Cdtr>\n";
        let with_agent =
            |id: &str| CT.replace(before, &format!("{}{before}", agent("CdtrAgt", id)));
        assert_eq!(
            check(&with_agent("            <BICFI>COBADEFFXXX</BICFI>\n")),
            vec![]
        );
        let xml = with_agent(&other_agent("NOTPROVIDED"));
        assert_one(&xml, line_of(&xml, "<Othr>"), "CdtrAgt is given as Othr");
    }

    const BIC: &str = "            <BICFI>COBADEFFXXX</BICFI>\n";

    /// A child of FinInstnId that DK doesn't allow in SEPA payments.
    fn bank_detail(name: &str) -> String {
        let content = match name {
            "ClrSysMmbId" => "\n              <MmbId>37040044</MmbId>\n            ",
            "PstlAdr" => "\n              <Ctry>DE</Ctry>\n            ",
            "LEI" => "529900T8BM49AURSDO55",
            _ => "Commerzbank",
        };
        format!("            <{name}>{content}</{name}>\n")
    }

    #[test]
    fn banks_are_identified_by_bic_or_othr_only() {
        for extra in ["ClrSysMmbId", "LEI", "Nm", "PstlAdr"] {
            // The debtor's bank of a direct debit, with and without a BIC.
            let xml = DD.replace(BIC, &format!("{BIC}{}", bank_detail(extra)));
            let text = format!("DbtrAgt/FinInstnId contains {extra}; DK allows only the BIC");
            assert_one(&xml, line_of(&xml, &format!("<{extra}>")), &text);
            let xml = DD.replace(BIC, &bank_detail(extra));
            assert_one(&xml, line_of(&xml, &format!("<{extra}>")), &text);
            // The creditor's bank of a credit transfer.
            let before = "        <Cdtr>\n";
            let bank = agent("CdtrAgt", &format!("{BIC}{}", bank_detail(extra)));
            let xml = CT.replace(before, &format!("{bank}{before}"));
            let text = format!("CdtrAgt/FinInstnId contains {extra}");
            assert_one(&xml, line_of(&xml, &format!("<{extra}>")), &text);
        }
        // Several of them in a file: each at its own line.
        let details = format!("{BIC}{}{}", bank_detail("Nm"), bank_detail("PstlAdr"));
        let xml = DD.replace(BIC, &details);
        assert_each(
            &xml,
            &[line_of(&xml, "<Nm>Commerzbank"), line_of(&xml, "<PstlAdr>")],
            "DbtrAgt/FinInstnId contains",
        );
        assert_eq!(check_without(&xml, &[Group::AccountsParties]), vec![]);
        // The old bank in a mandate amendment follows the same rule.
        let old_agent =
            OLD_AGENT.replace("</BICFI>", "</BICFI>\n                  <Nm>Alte Bank</Nm>");
        let xml = pain008(&old_agent);
        assert_one(
            &xml,
            line_of(&xml, "<Nm>Alte Bank"),
            "OrgnlDbtrAgt/FinInstnId contains Nm",
        );
        // Before ISO 2019 the BIC element is called BIC.
        let old = DD
            .replace("BICFI>", "BIC>")
            .replace("pain.008.001.08", "pain.008.001.02");
        assert_eq!(check(&old), vec![]);
    }

    #[test]
    fn banks_have_a_bic_or_othr_not_both() {
        let both = format!("{BIC}{}", other_agent("NOTPROVIDED"));
        let xml = DD.replace(BIC, &both);
        assert_one(
            &xml,
            line_of(&xml, "<FinInstnId>"),
            "DbtrAgt/FinInstnId has both a BIC and Othr",
        );
        // In a credit transfer the creditor's bank takes no Othr at all: one finding.
        let before = "        <Cdtr>\n";
        let xml = CT.replace(before, &format!("{}{before}", agent("CdtrAgt", &both)));
        assert_one(&xml, line_of(&xml, "<Othr>"), "CdtrAgt is given as Othr");
    }

    /// A party's <Id> with `content` inside <OrgId> or <PrvtId>.
    fn party_id(kind: &str, content: &[&str]) -> String {
        let mut id = format!("          <Id>\n            <{kind}>\n");
        for c in content {
            id += &match *c {
                "Othr" => "              <Othr>\n                <Id>4711</Id>\n              </Othr>\n".to_string(),
                "DtAndPlcOfBirth" => "              <DtAndPlcOfBirth>\n                <BirthDt>1980-01-01</BirthDt>\n                <CityOfBirth>Bonn</CityOfBirth>\n                <CtryOfBirth>DE</CtryOfBirth>\n              </DtAndPlcOfBirth>\n".to_string(),
                "LEI" => "              <LEI>529900T8BM49AURSDO55</LEI>\n".to_string(),
                bic => format!("              <{bic}>COBADEFFXXX</{bic}>\n"),
            };
        }
        id + &format!("            </{kind}>\n          </Id>\n")
    }

    #[test]
    fn organisations_have_one_identification() {
        for one in ["AnyBIC", "LEI", "Othr"] {
            assert_eq!(
                check(&creditor(&party_id("OrgId", &[one]))),
                vec![],
                "{one}"
            );
        }
        let xml = creditor(&party_id("OrgId", &["AnyBIC", "Othr"]));
        assert_one(
            &xml,
            line_of(&xml, "<OrgId>"),
            "Cdtr/Id/OrgId has AnyBIC and Othr; DK allows only one of them",
        );
        let xml = creditor(&party_id("OrgId", &["AnyBIC", "LEI"]));
        assert_one(&xml, line_of(&xml, "<OrgId>"), "has AnyBIC and LEI");
        let xml = creditor(&party_id("OrgId", &["Othr", "Othr"]));
        assert_one(
            &xml,
            line_of(&xml, "<OrgId>"),
            "has 2 Othr; DK allows at most 1",
        );
        // Before ISO 2019 the BIC is called BICOrBEI.
        let old = creditor(&party_id("OrgId", &["BICOrBEI", "Othr"]))
            .replace("pain.001.001.09", "pain.001.001.03");
        assert_one(&old, line_of(&old, "<OrgId>"), "has BICOrBEI and Othr");
    }

    #[test]
    fn the_debtor_may_combine_organisation_identifications() {
        let debtor = |id: &str| DD.replace(DEBTOR_NAME, &format!("{DEBTOR_NAME}{id}"));
        assert_eq!(
            check(&debtor(&party_id("OrgId", &["AnyBIC", "LEI", "Othr"]))),
            vec![]
        );
        let xml = debtor(&party_id("OrgId", &["Othr", "Othr"]));
        assert_one(&xml, line_of(&xml, "<OrgId>"), "Dbtr/Id/OrgId has 2 Othr");
    }

    #[test]
    fn persons_have_birth_data_or_one_other_identification() {
        for one in ["DtAndPlcOfBirth", "Othr"] {
            assert_eq!(
                check(&creditor(&party_id("PrvtId", &[one]))),
                vec![],
                "{one}"
            );
        }
        let xml = creditor(&party_id("PrvtId", &["DtAndPlcOfBirth", "Othr"]));
        assert_one(
            &xml,
            line_of(&xml, "<PrvtId>"),
            "Cdtr/Id/PrvtId has DtAndPlcOfBirth and Othr",
        );
    }

    #[test]
    fn unknown_scheme_codes_are_warnings() {
        let with_code = |kind: &str, code: &str| {
            creditor(&party_id(kind, &["Othr"])).replace(
                "                <Id>4711</Id>\n",
                &format!("                <Id>4711</Id>\n                <SchmeNm>\n                  <Cd>{code}</Cd>\n                </SchmeNm>\n"),
            )
        };
        // Every code of the ISO sets (edition 2Q2026) is known and named in the hint.
        assert_eq!(ORGANISATION_CODES.len(), 15);
        assert_eq!(PERSON_CODES.len(), 11);
        for (kind, codes, hint) in [
            ("OrgId", ORGANISATION_CODES, organisation_codes_hint()),
            ("PrvtId", PERSON_CODES, person_codes_hint()),
        ] {
            for code in codes {
                assert_eq!(check(&with_code(kind, code)), vec![], "{kind} {code}");
                assert!(hint.contains(code), "{kind} {code}");
            }
        }
        // The sets differ: USID is for organisations only.
        assert_eq!(check(&with_code("PrvtId", "USID")).len(), 1);
        for (kind, code, party) in [
            ("OrgId", "NIDN", "an organisation"),
            ("PrvtId", "DUNS", "a person"),
        ] {
            let xml = with_code(kind, code);
            let out = check(&xml);
            assert_eq!(out.len(), 1, "{out:?}");
            assert_eq!(out[0].severity, Severity::Warning);
            assert_eq!(out[0].line, Some(line_of(&xml, &format!("<Cd>{code}"))));
            assert!(
                out[0].text.contains(&format!("'{code}'")),
                "{}",
                out[0].text
            );
            assert!(out[0].text.contains(party), "{}", out[0].text);
            assert!(
                out[0].text.contains("(ISO external code list)"),
                "{}",
                out[0].text
            );
        }
    }

    #[test]
    fn control_sums_have_2_decimals() {
        let msg = "      <MsgId>MSG-1</MsgId>\n";
        let xml = CT.replace(msg, &format!("{msg}      <CtrlSum>10.000</CtrlSum>\n"));
        assert_one(
            &xml,
            line_of(&xml, "<CtrlSum>"),
            "CtrlSum 10.000 has more than 2",
        );
        let pmt = "      <PmtInfId>PMT-1</PmtInfId>\n";
        let xml = DD.replace(pmt, &format!("{pmt}      <CtrlSum>10.005</CtrlSum>\n"));
        assert_one(
            &xml,
            line_of(&xml, "<CtrlSum>"),
            "CtrlSum 10.005 has more than 2",
        );
        assert_eq!(
            check(&CT.replace(msg, &format!("{msg}      <CtrlSum>10.00</CtrlSum>\n"))),
            vec![]
        );
    }

    #[test]
    fn a_msg_id_shared_by_two_files_of_a_run_is_a_warning() {
        let mut ids = MessageIds::default();
        assert_eq!(ids.check(CT, "a.xml", "/in/a.xml", &[]), None);
        // The same file again (e.g. listed twice) is not a second file.
        assert_eq!(ids.check(CT, "a.xml", "/in/a.xml", &[]), None);
        let m = ids.check(DD, "b.xml", "/in/b.xml", &[]).unwrap();
        assert_eq!(m.severity, Severity::Warning);
        assert_eq!(m.line, Some(line_of(DD, "<MsgId>")));
        let text = "MsgId 'MSG-1' is also used by a.xml, which has other content";
        assert!(m.text.starts_with(text), "{}", m.text);
        assert!(m.hint.is_some());
        // A copy of the first file says so.
        let m = ids.check(CT, "copy.xml", "/in/copy.xml", &[]).unwrap();
        let text = "MsgId 'MSG-1' is also used by a.xml, which has the same content";
        assert!(m.text.starts_with(text), "{}", m.text);
        // Another MsgId, a switched-off group and files outside the DK rules.
        let other = DD.replace("MSG-1", "MSG-2");
        assert_eq!(ids.check(&other, "c.xml", "/in/c.xml", &[]), None);
        assert_eq!(
            ids.check(DD, "d.xml", "/in/d.xml", &[Group::References]),
            None
        );
        let camt = CT.replace("pain.001.001.09", "camt.053.001.08");
        assert_eq!(ids.check(&camt, "e.xml", "/in/e.xml", &[]), None);
    }

    #[test]
    fn disabled_groups_are_skipped() {
        let xml = DD
            .replace("<Cd>SEPA</Cd>", "<Cd>NURG</Cd>")
            .replace("E2E-1", "E2E_1/");
        assert_eq!(errors(&xml).len(), 3);
        let out = check_without(&xml, &[Group::PaymentType, Group::References]);
        assert_eq!(out.len(), 1, "{out:?}");
        assert!(
            out[0].text.contains("not allowed in IDs"),
            "{}",
            out[0].text
        );
        let all = [
            Group::Characters,
            Group::References,
            Group::PaymentType,
            Group::Creditor,
            Group::AmountsNames,
            Group::AddressesRemittance,
            Group::AccountsParties,
        ];
        assert_eq!(check_without(&xml, &all), vec![]);
        let other = DD.replace(
            "<IBAN>DE02120300000000202051</IBAN>",
            "<Othr>\n              <Id>202051</Id>\n            </Othr>",
        );
        assert_eq!(errors(&other).len(), 1);
        assert_eq!(check_without(&other, &[Group::AccountsParties]), vec![]);
    }

    #[test]
    fn groups_have_stable_names_for_the_settings() {
        let names = r#"["characters","references","payment-type","creditor","amounts-names","addresses-remittance","accounts-parties"]"#;
        let groups: Vec<Group> = serde_json::from_str(names).unwrap();
        assert_eq!(groups.len(), 7);
        assert_eq!(serde_json::to_string(&groups).unwrap(), names);
    }

    // DK rule for mandate amendments (AmdmntInfDtls).

    fn pain008(amendment: &str) -> String {
        DD.replace(
            "            <DtOfSgntr>2024-01-15</DtOfSgntr>\n",
            &format!(
                "            <DtOfSgntr>2024-01-15</DtOfSgntr>\n            <AmdmntInd>true</AmdmntInd>\n            <AmdmntInfDtls>\n{amendment}\n            </AmdmntInfDtls>\n"
            ),
        )
    }

    const SMNDA_ACCT: &str = "              <OrgnlDbtrAcct>
                <Id>
                  <Othr>
                    <Id>SMNDA</Id>
                  </Othr>
                </Id>
              </OrgnlDbtrAcct>";
    const IBAN_ACCT: &str = "              <OrgnlDbtrAcct>
                <Id>
                  <IBAN>DE89370400440532013000</IBAN>
                </Id>
              </OrgnlDbtrAcct>";
    const OLD_AGENT: &str = "              <OrgnlDbtrAgt>
                <FinInstnId>
                  <BICFI>COBADEFFXXX</BICFI>
                </FinInstnId>
              </OrgnlDbtrAgt>";

    #[test]
    fn smnda_alone_is_fine() {
        assert_eq!(check(&pain008(SMNDA_ACCT)), vec![]);
    }

    #[test]
    fn an_old_agent_alone_is_fine() {
        assert_eq!(check(&pain008(OLD_AGENT)), vec![]);
    }

    #[test]
    fn smnda_with_an_old_agent_is_an_error_at_the_agent() {
        let xml = pain008(&format!("{SMNDA_ACCT}\n{OLD_AGENT}"));
        assert_one(&xml, line_of(&xml, "<OrgnlDbtrAgt>"), "SMNDA");
    }

    #[test]
    fn an_old_iban_with_an_old_agent_is_an_error_too() {
        let xml = pain008(&format!("{IBAN_ACCT}\n{OLD_AGENT}"));
        let out = errors(&xml);
        assert_eq!(out.len(), 1, "{out:?}");
        assert!(!out[0].text.contains("SMNDA"), "{}", out[0].text);
    }

    #[test]
    fn each_amendment_block_is_checked_on_its_own() {
        // Account in the first block, agent in the second: both allowed.
        let xml = pain008(SMNDA_ACCT).replace(
            "            </AmdmntInfDtls>",
            &format!("            </AmdmntInfDtls>\n            <AmdmntInfDtls>\n{OLD_AGENT}\n            </AmdmntInfDtls>"),
        );
        assert_eq!(check(&xml), vec![]);
    }

    #[test]
    fn unformatted_single_line_files_are_checked() {
        let xml = pain008(&format!("{SMNDA_ACCT}\n{OLD_AGENT}"))
            .lines()
            .map(str::trim)
            .collect::<String>();
        let out = errors(&xml);
        assert_eq!(out.len(), 1, "{out:?}");
        assert_eq!(out[0].line, Some(1));
    }

    #[test]
    fn findings_are_written_in_the_chosen_language() {
        let _german = crate::i18n::scope(crate::i18n::Lang::De);
        let xml = DD.replace("E2E-1", "/E2E");
        let out = check(&xml);
        assert_eq!(out.len(), 1, "{out:?}");
        assert_eq!(
            out[0].text,
            "EndToEndId '/E2E' darf nicht mit '/' beginnen oder enden und kein '//' enthalten (DK-Regeln)."
        );
        assert_eq!(
            out[0].hint.as_deref(),
            Some("Diese EPC-Regel (EPC230-15) gilt für alle Referenzen und IDs. Banken können die Datei ablehnen.")
        );
        // Findings that go through `repeat` name their source in German too.
        let xml = DD.replace(
            "<Nm>Müller &amp; Söhne *$%</Nm>",
            &format!("<Nm>{}</Nm>", "x".repeat(71)),
        );
        let out = check(&xml);
        assert_eq!(out.len(), 1, "{out:?}");
        assert_eq!(
            out[0].text,
            "Dbtr/Nm hat 71 Zeichen; die DK erlaubt höchstens 70 (DK-Regeln)."
        );
    }
}

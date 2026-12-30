# SEPA Validator: check SEPA XML files (pain.001, pain.008, camt.053)

Validate SEPA payment and bank statement XML files against ISO 20022 XSD schemas, and catch the mistakes the schema can't see.

![Windows](https://img.shields.io/badge/Windows-10%2F11-blue) ![Tauri](https://img.shields.io/badge/Tauri-Rust%20%2B%20Svelte-24C8DB) ![License](https://img.shields.io/badge/License-MIT-green) [![Latest release](https://img.shields.io/github/v/release/lkasdorf/SEPA-Validator)](https://github.com/lkasdorf/SEPA-Validator/releases/latest) [![CI](https://github.com/lkasdorf/SEPA-Validator/actions/workflows/ci.yml/badge.svg)](https://github.com/lkasdorf/SEPA-Validator/actions/workflows/ci.yml)

![SEPA Validator showing a direct debit file with two errors and a warning; the selected error is highlighted in the XML viewer](docs/screenshot.png)

This repository contains:

- **SEPA Validator desktop app** (`app/`): a native Windows app (Tauri + Rust + Svelte) with a live, clickable validation log. **This is the recommended tool.**
- **CLI scripts** (`scripts/`): bash validators for Linux, macOS and WSL.

Both validate with **libxml2**. Everything runs locally; no file leaves your machine.

The original PowerShell/WinForms tool was retired in favour of the desktop app. It is still available at tag [`v1.0.0`](https://github.com/lkasdorf/SEPA-Validator/tree/v1.0.0/windows).

**Website:** [lkasdorf.github.io/SEPA-Validator](https://lkasdorf.github.io/SEPA-Validator/)

**Deutsch:** [Kurzbeschreibung auf Deutsch](#auf-deutsch), [Webseite auf Deutsch](https://lkasdorf.github.io/SEPA-Validator/de/)

---

## Auf Deutsch

**SEPA-XML-Dateien prüfen, bevor die Bank sie ablehnt.** SEPA Validator ist eine kostenlose Windows-App (Open Source, MIT-Lizenz), die SEPA-Zahlungsdateien und Kontoauszüge im XML-Format gegen die offiziellen XSD-Schemas prüft. Zusätzlich findet sie Fehler, die das Schema nicht erkennt. Alles läuft lokal: Keine Datei verlässt den Rechner.

![SEPA Validator mit einer Lastschriftdatei, in der zwei Fehler und eine Warnung gefunden wurden; der gewählte Fehler ist im XML markiert](docs/screenshot-de.png)

**Was die App prüft**

- **Überweisungen und Lastschriften** (pain.001, pain.008), Statusmeldungen (pain.002), Storno-Aufträge (pain.007) sowie **Kontoauszüge und Umsatzmeldungen** (camt.052, camt.053, camt.054).
- **Das passende Schema je Datei:** Die Deutsche Kreditwirtschaft hat für pain.001.001.09 drei Varianten mit demselben Namespace (SEPA, Eilüberweisung CCU, Auslandszahlung AXZ). Die App erkennt die Variante am Inhalt. Schweizer Dateien (Swiss Payment Standards) erkennt sie an der IBAN des Auftraggebers.
- **Plausibilität**, die kein XSD abdeckt: Anzahl und Kontrollsumme gegen die tatsächlichen Buchungen, IBAN-Prüfziffer, Ausführungs- oder Fälligkeitsdatum in der Vergangenheit, doppelte EndToEndIds, Mandatsdatum nach dem Fälligkeitsdatum, dieselbe MsgId in mehreren Dateien. Bei Kontoauszügen: Anfangssaldo plus Buchungen muss den Schlusssaldo ergeben.
- **DK-Belegungsrichtlinien** für SEPA-Überweisungen und -Lastschriften, die das Schema zulässt, die Banken aber ablehnen, als Fehler: z. B. Zeichensatz, Schrägstriche in Referenzen, CORE und B2B gemischt, Gläubiger-ID mit falscher Prüfziffer, Namen über 70 Zeichen, Adressen ohne Ort und Land, Konten ohne IBAN oder bei Mandatsänderungen `SMNDA` zusammen mit der alten BIC (`OrgnlDbtrAgt`).
- **Verständliche Meldungen mit Hinweis**, z. B. „Einen Punkt als Dezimaltrennzeichen verwenden, z. B. 1250.00.“ Ein Klick auf einen Fehler springt zur Zeile im formatierten XML.

**Außerdem:** Übersicht über Auftraggeber, Zahlungsblöcke und Summen; Umsatzliste mit GVC-Namen (nach Import der DK-Tabelle) und CSV-Export für Excel; Bearbeiten im Viewer (gespeichert wird immer eine Kopie); synthetische camt.053-Kontoauszüge aus einer Zahlungsdatei, um Kontoauszugs-Importe zu testen.

**Installation**

1. Unter [**Releases**](https://github.com/lkasdorf/SEPA-Validator/releases/latest) den Installer (`…-setup.exe`) oder die portable Version (`…-portable.exe`, ohne Installation) herunterladen. Alternativ über WinGet installieren: `winget install LeonKasdorf.SEPAValidator`. WinGet kann einige Versionen zurückliegen; die installierte App aktualisiert sich dann über **☰ → Nach Updates suchen…** selbst.
2. Starten. Die Dateien sind noch nicht signiert, daher warnt Windows SmartScreen eventuell: **Weitere Informationen → Trotzdem ausführen**.
3. Beim ersten Start unter **Schemas…** die XSD-Dateien importieren. Sie dürfen nicht mitgeliefert werden; Bezugsquellen wie [ebics.de](https://www.ebics.de/de/datenformate) stehen unter [Obtaining XSD schemas](#obtaining-xsd-schemas).

Die Oberfläche und die Meldungen gibt es auf Deutsch und Englisch. Die App folgt der Anzeigesprache von Windows; unter **☰ → Einstellungen…** lässt sich die Sprache festlegen. Fehler und Wünsche gerne als [Issue](https://github.com/lkasdorf/SEPA-Validator/issues), auch auf Deutsch.

---

## Desktop app (recommended)

A native Windows application that validates one or many files at once and lets you drill into exactly where each one fails.

### Features

- **Strict XSD validation.** Files that aren't well-formed fail with a located error. Values are checked exactly as written, so a stray space in an IBAN or an empty `<Nm></Nm>` is caught.
- **The right schema per file.** German credit transfers come in three DK subsets of pain.001.001.09 with the same namespace: SEPA, urgent euro (CCU) and foreign payments (AXZ). The app picks the subset from the content, falls back to another DK subset if that one accepts the file, and recognizes Swiss files by the debtor IBAN. The log names the XSD it used.
- **Plausibility checks** the schema can't express, reported as warnings:
  - `NbOfTxs` and `CtrlSum` checked against the actual transactions.
  - IBAN check digits (mod 97).
  - Execution or collection dates in the past.
  - Duplicate EndToEndIds.
  - Mandate signature dates (`DtOfSgntr`) after the collection date, in the future or before 1960 (a typo such as `0226` for `2026`).
  - Statements (camt): opening balance plus booked entries must equal the closing balance, and the transaction summary must match the entries.
- **DK usage rules** that the schema accepts but banks following the German DK rules reject, reported as **errors**. They apply to SEPA credit transfers and direct debits, not to Swiss files or the DK urgent and foreign subsets:
  - Character set: only the Latin characters, plus umlauts, ß, `& * $ %`; references and IDs without those extras.
  - No namespace prefixes on the elements.
  - References and IDs (`MsgId`, `PmtInfId`, `InstrId`, `EndToEndId`, `MndtId`) must not start or end with `/` or contain `//`.
  - Credit transfers: no `LclInstrm`, except `INST` for instant payments.
  - Direct debits: service level `SEPA`, `CORE` or `B2B` but not both in one file, `PmtTpInf` and `CdtrSchmeId` either in `PmtInf` or in the transaction, a valid creditor identifier (check digits), `AmdmntInfDtls` when `AmdmntInd` is true, and the debtor's address when the debtor's bank is outside the EU/EEA.
  - Mandate amendments (`AmdmntInfDtls`): `OrgnlDbtrAgt` must not be filled together with `OrgnlDbtrAcct` (for example `SMNDA` plus the old BIC).
  - Party names at most 70 characters; amounts with at most 2 decimals, between 0.01 and 999,999,999.99, in EUR for direct debits.
  - From pain.001.001.09 / pain.008.001.08 on: postal addresses with town and country and at most 2 address lines.
  - Remittance information: one `Ustrd` or one `Strd` (creditor reference `SCOR` only, at most 140 characters). An RF reference with wrong check digits is a warning.
  - `UltmtDbtr`/`UltmtCdtr` and `ChrgBr` on one level only; `ChrgBr` `SLEV` in direct debits; creditor identifier scheme `SEPA`.
  - Accounts as IBAN, never `Othr`; a bank by its BIC, or `NOTPROVIDED` without one, and nothing else in `FinInstnId` (no clearing code, name or address; in credit transfers the creditor's bank by BIC only); control sums with at most 2 decimals.
  - Party identification: one of BIC, `LEI` or `Othr` per organisation (the debtor may combine them), date and place of birth or one `Othr` per person. An unknown ISO scheme code is a warning.
  - The same `MsgId` in two files of one run is a warning, which says whether the files are copies.
- **Settings.** Menu → **Settings…** switches groups of DK usage rules off (all are on by default), e.g. the address rules if your bank still accepts unstructured addresses.
- **German and English.** The interface, the log messages and the exported reports are available in both languages. The app follows the display language of Windows; Menu → **Settings…** fixes it to Deutsch or English.
- **Readable messages with hints.** For example: "Use a dot as the decimal separator, e.g. 1250.00." or "Required element <InitgPty> is missing in <GrpHdr>."
- **Live log, click to the error.** Results stream in as files are validated. Click any error to jump to its line in a syntax-highlighted, pretty-printed XML viewer. Search with `Ctrl+F`, fold blocks, and **Cancel** a long run.
- **Overview, Remittance and Transactions tabs.**
  - The **Overview** shows the creditor or debtor and the `PmtInf` statistics for pain.001 and pain.008. For statements it shows the account, period, sequence number, balances and credit/debit totals.
  - **Transactions** has one row per transaction or statement entry, with search, sorting, exact sums per currency and CSV export for Excel.
  - Statement entries add booking date, **GVC** with its name, and the ISO bank transaction code. A click opens all details of the entry: parties, references, return reason, FX amounts, charges.
  - An **↗** button next to each IBAN checks it online on request.
- **Edit in the viewer.** Change the XML directly, **Validate** the edited text, and **Save copy** writes `NAME_edit1.xml`. The original is never overwritten.
- **Generate statement…** turns a pain.001 or pain.008 file into synthetic camt.053 statements, as if the bank had booked it. This is useful for testing statement imports.
- **Save formatted…** writes the indented XML as a new file. Values stay byte-identical, and the original is never touched.
- **Schemas… dialog.** Import the XSDs as `.xsd` files, a folder or a `.zip`, and see which are present. It also imports the DK GVC mapping table (`.xlsx`) for the GVC names. Neither is **bundled** (see below).
- **Export and convenience.** TXT/CSV export, light/dark theme, drag & drop, a Help/About menu with third-party licenses, and a built-in **auto-updater**.

![The Transactions tab with a camt.053 statement: booking dates, GVC names and ISO bank transaction codes](docs/screenshot-statement.png)

### Install

1. Download the latest release from the [**Releases**](https://github.com/lkasdorf/SEPA-Validator/releases/latest) page:
   - `SEPA-Validator-<version>-windows-x64-setup.exe` (installer), or
   - `SEPA-Validator-<version>-windows-x64-portable.exe` (single standalone executable, no installation).

   Or install it with WinGet: `winget install LeonKasdorf.SEPAValidator`. WinGet can be a few versions behind the latest release; the installed app then updates itself (step 3).
2. Run it. It needs the Microsoft **WebView2** runtime, which is preinstalled on current Windows 10/11. The executables are not code-signed yet, so SmartScreen may warn: choose **More info → Run anyway**.
3. To update, use **☰ → Check for Updates**. The installed app updates itself. The portable version offers the new portable file to download, so it never installs a second copy.

### First run: import the XSD schemas

The schemas are **not distributed** with the app because they are not redistributable.
1. Open **Schemas…**.
2. Download the schemas from the [official sources](#obtaining-xsd-schemas).
3. Import them as `.xsd` files, a folder or a `.zip`.
4. Optional: also import the DK table *Anhang 1 zu Anlage 3 – Datenformatstandards* (`.xlsx`, from ebics.de) to see the names of GVCs in statements.

The badge in the toolbar shows how many of the expected schemas are present.

### Build from source

```sh
cd app
npm install
npx tauri dev                 # run with hot reload
npx tauri build               # build the installer -> app/src-tauri/target/release/bundle/
```

First-time native setup is documented in [`app/README.md`](app/README.md): vcpkg + libxml2, libclang and a local `.cargo/config.toml`. How releases are built and signed is described in [`RELEASING.md`](RELEASING.md).

---

## Supported SEPA formats

Provide the matching XSD via the Schemas… dialog (desktop app) or `xml_schema/` (CLI).

| Format | Description |
|--------|-------------|
| pain.001.001.03 / .09 | Credit transfers (`.09` is current; see the DK subsets below) |
| pain.002.001.10 | Payment status reports |
| pain.007.001.09 | Payment reversals (the app uses the GBIC variant) |
| pain.008.001.02 / .08 | Direct debits (`.08` is current) |
| camt.052.001.08 | Bank-to-customer account report (intraday) |
| camt.053.001.08 | Bank-to-customer statement |
| camt.054.001.08 | Bank-to-customer debit/credit notification |
| container.nnn.001.GBIC4 / GBIC5 | DK/GBIC container |

### DK subsets of pain.001.001.09 (desktop app)

The Deutsche Kreditwirtschaft publishes three schemas for pain.001.001.09 that share one namespace. The app picks one per file:

| Schema | Used for | Picked when the file has |
|--------|----------|--------------------------|
| `pain.001.001.09_AXZ_GBIC_5.xsd` | Foreign payments and cheques (AXZ) | a non-EUR amount, `EqvtAmt`, `ChrgBr` DEBT/CRED, `PmtMtd` CHK, or a service level other than SEPA/URGP |
| `pain.001.001.09_CCU_GBIC_5.xsd` | Urgent euro transfers (CCU) | service level URGP or `ChrgBr` SHAR |
| `pain.001.001.09.xsd` (DK SEPA, GBIC_5) | SEPA and instant credit transfers | anything else |

If the picked schema rejects the file but another DK subset accepts it, that one is used. Swiss files (below) are always checked against the Swiss schema.

### Swiss Payment Standards (desktop app only)

| Format | Description |
|--------|-------------|
| pain.001.001.09.ch.03 | Swiss credit transfer (SPS 2025/2026) |
| pain.008.001.02.ch.03 | Swiss direct debit (CH-DD / LSV+) |
| pain.008.001.02.chsdd.02 | SEPA direct debit, Swiss variant |

The Swiss pain.008 variants have their own namespaces. The Swiss pain.001 shares the ISO namespace with the standard pain.001.001.09, so the app picks the Swiss schema per file. It does so when:
- the first debtor account (`DbtrAcct` IBAN) is Swiss or Liechtenstein (`CH…`/`LI…`), or
- `xsi:schemaLocation` names a `.ch.` schema.

Creditor accounts don't count: a German payer sending money to a Swiss account is still checked against the standard schema. The result shows which schema was used.

## Obtaining XSD schemas

The XSD schema files are **not included** in this repository. Download them from the official sources:

| Source | Schemas | URL |
|--------|---------|-----|
| ISO 20022 | pain.001, pain.002, pain.008, camt.052/053/054, … | [iso20022.org](https://www.iso20022.org/catalogue-of-iso-20022-messages) |
| Deutsche Kreditwirtschaft (DK) | GBIC variants for German SEPA | [die-dk.de](https://die-dk.de/themen/zahlungsverkehr/) |
| EBICS (Germany) | German SEPA data formats & schemas (incl. AXZ, CCU, camt) and the GVC mapping table | [ebics.de](https://www.ebics.de/de/datenformate) |
| SIX (Switzerland) | Swiss Payment Standards (`.ch.` schemas) | [six-group.com](https://www.six-group.com/en/products-services/banking-services/payment-standardization/standards/iso-20022.html) |
| EPC | EPC SEPA scheme rulebooks | [europeanpaymentscouncil.eu](https://www.europeanpaymentscouncil.eu/document-library) |

For the **desktop app**, import the downloaded files via the **Schemas…** dialog. For the **CLI**, place the `.xsd` files in `xml_schema/`, or pass `--schema-dir`.

---

## CLI (Linux / macOS / WSL)

Requires `xmllint`: `sudo apt install libxml2-utils`, or `brew install libxml2` on macOS. Validation never touches the network (`xmllint --nonet`).

```bash
# Validate a single file, multiple files, or a whole folder
./scripts/validate.sh payment.xml
./scripts/validate.sh file1.xml file2.xml
./scripts/validate.sh /path/to/xml/files/

# Options
./scripts/validate.sh --schema-dir ./my-schemas payment.xml   # custom schema directory
./scripts/validate.sh --export report.txt *.xml               # text report with every error per file
./scripts/validate.sh --csv report.csv *.xml                  # CSV (RFC 4180), all errors of a file in one cell
./scripts/validate.sh -q *.xml                                # quiet: errors + summary only
```

The batch and data-curation helpers additionally need `rg` ([ripgrep](https://github.com/BurntSushi/ripgrep)):

- `scripts/validate_all.sh` batch-validates a folder tree and writes a CSV report.
- `scripts/rename_xml_by_date_company_format.sh` renames files to `YYYYMMDD_COMPANY_FORMAT.xml`.
- `scripts/rename_xml_by_schema.sh` renames files to `YYYYMMDD_BIC_FORMAT.xml`.

---

## Project structure

```
app/                    # Desktop app: Tauri + Rust + Svelte
  src/                  #   Svelte/TypeScript frontend
  src-tauri/            #   Rust backend (libxml2 validation, plausibility checks, schema import, updater)
scripts/                # Bash CLI validators, renaming helpers, release and notices tooling
docs/                   # Screenshots and design notes
site/                   # Project website (GitHub Pages), English and German; help pages in site/articles/
xml_schema/             # Your XSD schema files (not included; download from the sources above)
```

## Code signing policy

Releases are not code-signed yet. What will be signed once they are, the team roles and the privacy policy are in [`CODE_SIGNING_POLICY.md`](CODE_SIGNING_POLICY.md).

## License

[MIT](LICENSE). Third-party components and their licenses are listed in [`app/THIRD-PARTY-NOTICES.txt`](app/THIRD-PARTY-NOTICES.txt).

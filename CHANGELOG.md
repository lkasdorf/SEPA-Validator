# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [2.13.0] - 2026-12-21

### Added
- **The interface is available in German and English.** Menu → **Settings…** has a new language choice: Automatic, Deutsch or English. Automatic follows the display language of Windows and uses English if it is neither German nor English. Everything switches at once: buttons, dialogs, tables, the search in the XML viewer and the exported reports. The messages and hints in the validation log are German too; they appear in the new language after the next validation, which the settings dialog offers right away. Raw messages of the XSD check stay in English, their plain-language hints are translated.

## [2.12.0] - 2026-12-21

### Changed
- **Every finding is listed at its own line.** Errors and warnings that occur more than once are no longer combined into one message with "N more in this file" or "N more transactions in this payment block too". This covers the DK rules (e.g. names over 70 characters, amounts, addresses, remittance information, PmtTpInf/CdtrSchmeId on both or neither level) and past execution or collection dates per payment block. A file with many findings now has a correspondingly long log; the Errors/Warnings filter and the search help to narrow it down.
- **Every wrong mandate signature date is its own warning.** Until now a file got one signature date warning plus "N more in this file", so the other wrong dates (e.g. `9999-12-31` next to `0226-12-15`) and their lines stayed hidden. Now each `DtOfSgntr` that is in the future, after the collection date or before 1960 is listed with its line.

## [2.11.0] - 2026-12-21

### Added
- **Implausibly old mandate signature dates are a warning.** A `DtOfSgntr` before 1960 is almost always a typo in the year (e.g. `0226-12-15` instead of `2026-12-15`); the schema accepts it. Direct debits did not exist before the 1960s, so old migrated mandates are not affected. Like the other signature date warnings, it is shown once per file with the number of further ones.

## [2.10.0] - 2026-11-23

### Added
- **DK rule: a bank is identified by its BIC or `Othr` only.** In SEPA credit transfers and direct debits, `FinInstnId` of `DbtrAgt`, `CdtrAgt` and `OrgnlDbtrAgt` must not contain a clearing code (`ClrSysMmbId`), an `LEI`, a name (`Nm`) or an address (`PstlAdr`), and not both a BIC and `Othr`. Such files are now reported as errors. The rule is in the settings group "Accounts, banks and party IDs". Foreign and urgent payments (AXZ, CCU) and Swiss files, where these elements are allowed, are not affected.

## [2.9.1] - 2026-11-23

### Fixed
- **Two ISO scheme codes no longer cause a warning.** `BANK` for a person (`PrvtId`) and `USID` for an organisation (`OrgId`) are in the ISO external code sets, but 2.9.0 reported them as unknown. The lists now match the official edition 2Q2026.

## [2.9.0] - 2026-11-17

### Added
- **More DK usage rules** for SEPA credit transfers and direct debits, reported as errors:
  - An account (`DbtrAcct`, `CdtrAcct`) given as `Othr` instead of an IBAN.
  - A bank without a BIC whose `FinInstnId/Othr/Id` is anything but `NOTPROVIDED`; in a credit transfer, a creditor's bank (`CdtrAgt`) given as `Othr` at all.
  - Party identification: an organisation (`OrgId`) with more than one of BIC, `LEI` and `Othr` (the debtor and ultimate debtor may combine them), a person (`PrvtId`) with both `DtAndPlcOfBirth` and `Othr`, or more than one `Othr`. A scheme code (`SchmeNm/Cd`) that is not in the ISO code list is a warning.
  - A control sum (`CtrlSum`) with more than 2 decimal places.
- **A MsgId shared by two files of a run is a warning.** Banks use the `MsgId` to detect files that were submitted twice. The warning says whether the other file is a copy with the same content or another file.
- **Mandate signature dates are checked.** A `DtOfSgntr` after the collection date or in the future is a warning (once per file, with the number of further ones).
- **Settings: a seventh rule group**, "Accounts, banks and party IDs", for the account, bank and party identification rules. It is on by default; saved settings stay valid.

## [2.8.0] - 2026-11-16

### Added
- **More DK usage rules.** Further limits that the DK schemas set but the ISO schemas don't, reported as errors for SEPA credit transfers and direct debits:
  - Names of parties (debtor, creditor, ultimate parties, initiating party) longer than 70 characters.
  - Amounts with more than 2 decimal places or outside 0.01 to 999,999,999.99; direct debits in a currency other than EUR.
  - From pain.001.001.09 and pain.008.001.08 on: a postal address without town (`TwnNm`) or country (`Ctry`), or with more than 2 address lines.
  - Remittance information: more than one `Ustrd` or `Strd`, both together, anything but the creditor reference in `Strd`, a reference type other than `SCOR`, or more than 140 characters in `Strd`. An RF creditor reference with wrong check digits is a warning.
  - `UltmtDbtr` (credit transfers), `UltmtCdtr` (direct debits) and `ChrgBr` given both in `PmtInf` and in the transaction; `ChrgBr` other than `SLEV` in a direct debit.
  - A creditor identifier whose scheme name is not `SEPA`.
  - Findings that repeat throughout a file are reported once, at the first occurrence, with the number of further ones.
- **Settings: switch DK rule groups off.** Menu → **Settings…** has six groups of DK usage rules (character set, references and IDs, payment type and levels, creditor ID and mandate, amounts and names, addresses and remittance information). All are on by default; switch a group off if your bank doesn't apply it. XSD validation and the other checks always run. The choice is kept for the next start, and after a change the dialog offers to validate the open files again.

## [2.7.0] - 2026-11-16

### Added
- **DK usage rules are checked.** Some files pass the XSD but break the usage rules of the German banking industry (DK), and banks reject them. Such violations in SEPA credit transfers and direct debits are now reported as errors:
  - Characters outside the DK character set, and namespace prefixes.
  - References and IDs that start or end with `/` or contain `//`.
  - A `LclInstrm` in a credit transfer other than `INST`.
  - In direct debits: a service level other than `SEPA`, `CORE` and `B2B` mixed in one file, `PmtTpInf` or `CdtrSchmeId` missing or given on both levels, a creditor identifier with wrong check digits, `AmdmntInd` true without `AmdmntInfDtls`, and a missing debtor address when the debtor's bank is outside the EU/EEA.
  - In a mandate amendment (`AmdmntInfDtls`), `OrgnlDbtrAgt` together with `OrgnlDbtrAcct`, for example `SMNDA` plus the old BIC.

### Changed
- **Publisher shown as "Leon Kasdorf".** Apps & features and the file properties of the program now name Leon Kasdorf as the publisher instead of "sepa". The automatic update installs over the existing version as before. If you upgrade by running the new installer yourself and it shows "Unable to uninstall!", choose **Do not uninstall** on the next page to install over the old version.

## [2.6.1] - 2026-11-08

### Fixed
- **Statement columns disappeared in narrow windows.** In the Transactions tab of a camt file, the Counterparty and Remittance info columns shrank to nothing when the viewer was narrower than about 1300 px; the table now scrolls sideways instead.

## [2.6.0] - 2026-11-08

### Added
- **DK foreign payments (AXZ) and urgent euro transfers (CCU) are told apart from SEPA.** The DK publishes three subsets of pain.001.001.09 with the same namespace. The app now picks the subset from the file's content and validates against `pain.001.001.09_AXZ_GBIC_5.xsd`, `pain.001.001.09_CCU_GBIC_5.xsd` or the SEPA schema:
  - foreign: a non-EUR amount, `EqvtAmt`, `ChrgBr` DEBT/CRED, `PmtMtd` CHK, or a service level other than SEPA/URGP;
  - urgent: URGP or SHAR;
  - SEPA: everything else.
  If that guess fails but another DK subset accepts the file, that one is used. Swiss files (debtor IBAN CH/LI) still go to the Swiss schema. Before, foreign and urgent payments were always reported as invalid SEPA files.
- **The log names the schema it checked against**, e.g. `Checked against pain.001.001.09_AXZ_GBIC_5.xsd · Foreign payment (DK AXZ)`.
- **Account statements (camt.052, camt.053, camt.054).** `camt.052.001.08` (intraday report) and `camt.053.001.08` (statement) are validated alongside `camt.054.001.08`.
  - New plausibility checks for each report, statement or notification: opening booked balance (`OPBD`/`PRCD`) plus booked entries must equal the closing balance `CLBD`, and the `TxsSummry` counts, sums and net amount must match the entries.
  - **Overview:** account, owner, BIC, statement ID, sequence numbers, period, balances and credit/debit totals.
  - **Transactions:** one row per entry with booking date, counterparty, **GVC** (DK business transaction code) and **ISO code** (`PMNT-RCDT-ESCT`). Debits are negative in the amounts, the sums, sorting and the CSV.
  - **Entry details:** a click on an entry shows everything it carries:
    - posting text, value date;
    - parties with accounts and BICs, ultimate parties;
    - creditor ID, mandate ID, EndToEndId, creditor reference, purpose;
    - return reason;
    - instructed and counter-value amounts, exchange rate, charges;
    - batch data and bank references.
- **GVC names.** **Schemas…** also imports the DK mapping table *Anhang 1 zu Anlage 3 – Datenformatstandards* (`.xlsx`, its ZIP from ebics.de, or a folder). Statement entries then show the GVC's name, e.g. `166 SEPA Credit Transfer (Einzelbuchung-Haben)`, chosen by GVC, ISO code and debit/credit side. Like the XSDs, the table is not bundled.
- `container.nnn.001.GBIC5` (DK SEPA container from DFÜ V3.9) is recognized.
- **Generate a bank statement from a payment file.** With a pain.001 or pain.008 file selected, **Generate statement…** in the XML tab writes camt.053.001.08 statements next to it, as if the bank had booked the file: one statement per account and booking day, each day's closing balance opening the next. The opening balance is entered in the dialog (default 10,000.00 EUR). Files are named `<file>_camt053_YYYYMMDD.xml` (with the last 4 IBAN characters when the file covers several accounts, more if two accounts share them) and never overwrite anything (`_1`, `_2`). The new statements are added to the file list and validated. Account, counterparties, references and remittance text come from the source; everything the bank would add is synthetic (`SYNTH-` IDs, "SYNTHETIC TEST BANK"). Only EUR is booked; files with other currencies, unreadable amounts or invalid IBANs are refused with the reasons listed. The dialog warns when `camt.053.001.08.xsd` hasn't been imported yet. Statement creation times are UTC (`Z`) and never before the end of the booking day.
- **Edit files in the XML viewer.** Type directly in the viewer; the bar then shows **● Modified** with **Validate**, **Save copy** and **Discard**.
  - **Validate** checks the edited text without saving it, with the same schema, variant and plausibility checks. Well-formed text is re-indented first, so the log's line numbers always match the viewer. The log says when it shows the edited text rather than the file on disk.
  - **Save copy** (or Ctrl+S) writes `NAME_edit1.xml` next to the original (`_edit2`, … if taken; editing a copy counts on). The original is never overwritten. The copy appears under the original in the file list, validated and selected.
  - **Discard** puts the file's text back; Ctrl+Z brings the edits back.
  - Unsaved edits are kept per file while you switch files (a dot in the file list marks them). Closing the app or validating other files asks first.
  - Large files are editable too.

### Fixed
- **Text in `<![CDATA[...]]>` was ignored** in the Overview, Remittance and Transactions views of pain and camt files. Names, amounts and remittance text written that way were missing, and a camt amount that could not be read skipped the balance check.

## [2.5.0] - 2026-10-16

### Added
- **Transactions tab.** One row per transaction with name, IBAN, amount and remittance info of the counterparty (`Cdtr`/`CdtrAcct` for credit transfers, `Dbtr`/`DbtrAcct` for direct debits); direct debits also show the mandate ID and signature date (`MndtRltdInf`). Only the visible rows are rendered, so files with tens of thousands of transactions stay responsive. **Export CSV** writes the table for Excel (`;`-separated, decimal comma, UTF-8 with BOM). A search field filters by name, IBAN, remittance info and mandate ID (case-insensitive, every word must match, Esc clears); the export then contains only the matching rows, with their original numbers. The toolbar shows the exact sum of the amounts per currency, for the matching rows and for the whole file. Click a column header to sort (ascending, descending, back to file order); the export follows the shown order.
- **Online IBAN check.** A **↗** button next to every IBAN (Transactions tab, creditor/debtor in the Overview) opens ibancalculator.com in the browser with that IBAN, showing validity, bank and BIC. Only that one IBAN leaves the computer, and only on click; the Privacy tab says so.

### Fixed
- **XML viewer broke after switching files while another tab was open.** If a very large file (roughly 350,000 or more formatted lines) was loaded while Overview, Remittance or Transactions was showing, the next file switch threw an error in the viewer and it stayed broken until restart. The viewer now starts fresh for every file.

## [2.4.0] - 2026-10-16

### Added
- **Debtor in the Overview for credit transfers (pain.001).** The ordering party (`Dbtr`) of the first payment block is shown with name, IBAN and BIC (`BIC` or `BICFI`), like the creditor block for direct debits. Before, credit transfer files showed no party or bank at all.

## [2.3.0] - 2026-10-09

### Added
- **Plausibility checks** beyond the XSD, shown as warnings with a line to jump to and a hint:
  - `NbOfTxs` and `CtrlSum`, in `GrpHdr` and in every `PmtInf`, are checked against the actual transactions (amounts compared exactly as decimals).
  - IBAN check digits (mod 97).
  - Requested execution and collection dates in the past (the DK value `1999-01-01`, "as soon as possible", is accepted). Many affected payment blocks produce one warning.
  - EndToEndIds used more than once (`NOTPROVIDED` excepted).
  A schema-valid file with such findings is shown as **Warnings** instead of OK.
- **Readable error messages with hints.** Namespace prefixes such as `{urn:iso:std:iso:20022:tech:xsd:pain.001.001.09}` are removed. Common mistakes get a plain-language hint below the message: a missing or unexpected element, a code that isn't in the allowed list, a decimal comma, leading or trailing spaces, an empty value, or a value that is too long. Hints are included in the TXT export.
- **Empty state** with a drop zone, Select Files/Folder buttons and a warning when schemas are missing; a drop overlay shows while files are dragged over the window.
- **Save formatted…** in the XML tab saves the indented XML shown in the viewer as a new file, next to the original as `<name>_formatted.xml` by default. Only whitespace between tags changes; all values stay byte-identical, and the original file is never overwritten.
- **Cancel** button while a validation runs. The UI stops at once, and the backend stops after the file it is currently validating.
- **Third-party licenses.** About → Licenses can show the full license texts of every bundled component (Rust crates, the npm packages in the frontend, libxml2 and zlib). The same `THIRD-PARTY-NOTICES.txt` is attached to each release.

### Changed
- The legacy PowerShell/WinForms tool (`windows/`) was removed from master. It remains available at tag `v1.0.0`.
- libxml2 is now built without iconv support, so the app no longer links LGPL-licensed libiconv. SEPA files are UTF-8, so validation is unaffected.

### Fixed
- **Files that are not well-formed XML are no longer reported OK.** Truncated files, a bare `&`, control characters, a second root element or text after `</Document>` now fail with a located error. Before, libxml's recovery mode silently repaired them.
- **Pretty-printing no longer changes the verdict.** Leading or trailing spaces in values (e.g. ` DE89…` in `<IBAN>`, `COBADEFFXXX ` in `<BIC>`) and empty fields like `<Nm></Nm>` are now validated exactly as they appear in the file. Before, they were trimmed or padded and passed.
- **A single bad file no longer stops the run.** DOCTYPE declarations are rejected, undefined entities are reported, and an internal error marks just that file as an error. The run always finishes; before, the UI could hang at "Validating…".
- Error line numbers above 65,535 are reported correctly (they were capped at 65535).
- Parse errors now show their line and column.
- **CLI (`scripts/validate.sh`):**
  - The TXT export lists every error of a file, not just the first.
  - The CSV export is valid RFC 4180: quotes are doubled, and all errors of a file go into one cell.
  - `--schema-dir`, `--export` and `--csv` without a value give a clear error instead of a bash crash.
  - DK/GBIC container files are recognised.
- **The portable exe no longer installs a second copy when updating.** It used to run the NSIS installer like the installed app. It now detects that it is portable (no uninstaller next to it) and offers the new portable file to download instead.
- `validate_all.sh` and the rename scripts stop with a clear message when `rg` (ripgrep) is missing. Before, they silently reported every file as NO_SCHEMA or dated it 00000000.
- **Starting a new validation while one is running no longer mixes results.** Each run has an id, late events from an older run are ignored, and the backend stops the older run.
- **The XML viewer and Overview/Remittance tabs no longer show the previous file.** Before, a slower load could overwrite a newer selection. The viewer is dimmed while a file loads, and clicking an error doesn't jump while the text still belongs to another file.
- **Re-validating the same file reloads its content.** Before, the viewer and Overview kept showing the old text and summary.
- Error-line highlighting no longer breaks when errors are reported out of line order.
- Dropping a large folder no longer blocks the window while the folder is scanned.
- **Log panel no longer overflows** at the default window size. Long messages wrap, the filter buttons stay visible, and the window no longer scrolls. At the minimum window size the XML viewer keeps at least 280 px.
- **Readable status colors and badges.** The dark-mode WARN and ERROR badges, green text in light mode and red text on dark panels now meet the WCAG AA contrast ratio (4.5:1); a test guards the theme colors.
- A valid file's log says so instead of "No matches", and status labels use the singular where needed ("1 error", "1 warning").

### Security
- **Content Security Policy enabled.** Scripts load only from the app itself, so injected inline scripts and event handlers are blocked.
- **Links are allow-listed.** The app opens only `https://` links to github.com, ebics.de and six-group.com. Local paths, network shares, `file:` and other protocol handlers are refused.
- **Exports are path-checked.** The app writes only `.txt`/`.csv` files into an existing folder on a local drive. The unused raw file-read command was removed.
- The CLI scripts call `xmllint --nonet`, so validation never fetches anything from the network.
- **ZIP schema import hardened.** Entries with names Windows would resolve outside the schema folder (such as `C:evil.xsd`) are skipped, schema files are capped at 10 MB, and a failed or oversized import leaves no partial file behind.

## [2.2.0] - 2026-09-19

### Added
- **Swiss Payment Standards (SIX)**: validates Swiss credit transfers (`pain.001.001.09.ch.03`), Swiss direct debits (`pain.008.001.02.ch.03`), and Swiss SEPA direct debits (`pain.008.001.02.chsdd.02`). The Swiss pain.001 shares the ISO namespace, so the app checks each file: the Swiss schema is used when the first debtor IBAN is `CH`/`LI` or `xsi:schemaLocation` names a `.ch.` schema.
- Schemas… dialog: **Download CH…** opens the SIX schema page (the existing button is now **Download DE…**).

## [2.1.0] - 2026-06-21

### Added
- **Help / About menu** (the ☰ button in the toolbar): an **About** dialog (version, description, MIT license, GitHub links), plus **Keyboard Shortcuts**, **Licenses** (open-source components and a note that the XSD schemas are not bundled), and a **Privacy** statement (all validation runs locally).
- Menu actions: **Check for Updates…**, **Documentation**, **Changelog**, **Report an Issue**, and **Copy Diagnostics** (version, WebView2 version, schema status — for bug reports).
- **Built-in auto-updater**: the app can check GitHub for a newer released version and download, verify (signed), install, and restart in-app. Stable channel — pre-releases are not offered automatically.

### Changed
- **Visual redesign of the desktop app** toward a calm, instrument-like look:
  - The toolbar is now a quiet neutral surface instead of a solid blue bar; the accent colour is a deliberate "ledger ink" blue (`#1f53c2`, lighter in dark mode), reserved for the single primary action, the selected file/tab, and the progress bar.
  - One shared button system (primary / ghost / segmented control) replaces the three divergent button styles that existed across the toolbar, viewer bar, log filters, and dialogs.
  - Structured payment data is now set in a monospace, tabular-figure "ledger" treatment: IBAN, BIC, creditor identifier, the `PmtInf` statistics table, transaction origins, schema namespaces/filenames, and log line locators all line up for scanning and copying.
  - A spacing scale, a shared muted-text colour, and design tokens replace ad-hoc paddings and hard-coded greys.
- **The entire UI is now in English** (tabs, dialogs, status, empty states) — the former German labels are gone. The payment tabs are now **Overview** and **Remittance** (previously *Übersicht* / *Verwendungszweck*), and the remittance CSV export uses English headers (`#;Origin;Remittance info`).

### Accessibility
- Visible keyboard-focus rings on all interactive controls (buttons, list rows, tabs, filters).
- `prefers-reduced-motion` is now respected (animations and transitions are reduced).

## [2.0.0] - 2026-06-20

### Added
- New native Windows desktop app (`app/`) built with **Tauri + Rust + Svelte**, replacing the PowerShell/WinForms tool.
- Live, streaming validation log — files appear and update as they are validated.
- Click an error or warning to jump to its line in a syntax-highlighted XML viewer.
- Filter the log by severity (errors / warnings / all) and full-text search.
- System-aware light/dark theme with a manual toggle.
- Export validation results as TXT or CSV.
- Drag & drop files or folders (folders scanned recursively).
- Custom application icon.
- Resizable side panels (draggable gutters between the file list, viewer, and log).
- Pretty-printed XML in the viewer — readable even when the source is all on one line.
- Clicking an error scrolls its line to the center of the viewer and highlights it with a brief flash.
- Search within the open XML — `Ctrl+F` or a **Search** button opens a find panel that highlights matches and steps through them (next/previous).
- Collapse XML blocks in the viewer — fold arrows in the gutter fold individual elements, plus **Collapse all** / **Expand all** buttons.
- Per-file payment overview in an **Übersicht** tab: a creditor (`Cdtr`) block (name, IBAN, BIC, creditor identifier) and a `PmtInf` statistics table (block count, `NbOfTxs`, `CtrlSum`, `SvcLvl/Cd`, `LclInstrm`, `SeqTp`, execution/collection date) for pain.001 and pain.008.
- **Verwendungszweck** tab: one entry per transaction showing its origin (`InstrId`, falling back to `EndToEndId`) and remittance info (`Ustrd`), with a warning banner + red marker for empty/missing purposes, and a **CSV export** of the table.
- **Schemas… dialog** to manage XSD schemas: shows which are present/missing, imports `.xsd` files, folders, or `.zip` bundles into a per-user schema folder, opens that folder, and links to the official download source.
- Lean viewer mode for large XML files (over 10 MB): syntax highlighting and folding are disabled to keep scrolling, searching, and tab-switching responsive.

### Changed
- XSD validation engine moved from .NET (`System.Xml.Schema`) to **libxml2** (Rust `libxml` crate). Valid/invalid verdicts are equivalent; error message wording differs.
- XSD schemas are **no longer embedded** in the binary — they are loaded at runtime from a per-user folder and imported via the Schemas… dialog (so the app ships without the non-redistributable schemas).

### Fixed
- Switching from the Übersicht tab back to the XML tab no longer leaves the XML viewer empty (the viewer is kept mounted instead of being recreated).

## [1.0.0] - 2026-03-24

### Added
- Initial release: native Windows GUI SEPA XML Validator (PowerShell/WinForms) with full XSD validation, drag & drop, file/folder selection, batch validation, and TXT export.
- Bash CLI scripts for validation, batch validation, and renaming XML files by date/company/schema.

[Unreleased]: https://github.com/lkasdorf/SEPA-Validator/compare/v2.13.0...HEAD
[2.13.0]: https://github.com/lkasdorf/SEPA-Validator/compare/v2.12.0...v2.13.0
[2.12.0]: https://github.com/lkasdorf/SEPA-Validator/compare/v2.11.0...v2.12.0
[2.11.0]: https://github.com/lkasdorf/SEPA-Validator/compare/v2.10.0...v2.11.0
[2.10.0]: https://github.com/lkasdorf/SEPA-Validator/compare/v2.9.1...v2.10.0
[2.9.1]: https://github.com/lkasdorf/SEPA-Validator/compare/v2.9.0...v2.9.1
[2.9.0]: https://github.com/lkasdorf/SEPA-Validator/compare/v2.8.0...v2.9.0
[2.8.0]: https://github.com/lkasdorf/SEPA-Validator/compare/v2.7.0...v2.8.0
[2.7.0]: https://github.com/lkasdorf/SEPA-Validator/compare/v2.6.1...v2.7.0
[2.6.1]: https://github.com/lkasdorf/SEPA-Validator/compare/v2.6.0...v2.6.1
[2.6.0]: https://github.com/lkasdorf/SEPA-Validator/compare/v2.5.0...v2.6.0
[2.5.0]: https://github.com/lkasdorf/SEPA-Validator/compare/v2.4.0...v2.5.0
[2.4.0]: https://github.com/lkasdorf/SEPA-Validator/compare/v2.3.0...v2.4.0
[2.3.0]: https://github.com/lkasdorf/SEPA-Validator/compare/v2.2.0...v2.3.0
[2.2.0]: https://github.com/lkasdorf/SEPA-Validator/compare/v2.1.0...v2.2.0
[2.1.0]: https://github.com/lkasdorf/SEPA-Validator/compare/v2.0.0...v2.1.0
[2.0.0]: https://github.com/lkasdorf/SEPA-Validator/compare/v1.0.0...v2.0.0
[1.0.0]: https://github.com/lkasdorf/SEPA-Validator/releases/tag/v1.0.0

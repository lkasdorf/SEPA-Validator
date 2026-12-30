# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Project Overview

SEPA XML Validator: validates SEPA payment XML files against ISO 20022 XSD schemas, plus plausibility checks the schema can't express. Also serves as a local data curation workspace for triaging XML payment files.

The product is a **Tauri + Rust + Svelte** desktop app (`app/`, Windows-only) with a live, clickable, filterable validation log. Bash CLI scripts (`scripts/`) cover batch validation and renaming. The original PowerShell/WinForms tool was removed from master; it remains at tag `v1.0.0` (`windows/`).

## Key Commands

### Tauri/Rust App (on Windows): `app/`
```sh
cd app && npm install
npx tauri dev                      # run with hot-reload
npm run check && npm test          # svelte-check + vitest (frontend)
node scripts/third-party-notices.mjs   # regenerate app/THIRD-PARTY-NOTICES.txt after dependency changes (CI checks it)
cd src-tauri && cargo test         # backend tests; unit tests use the committed mini XSD in
                                   # tests/fixtures/, the 2 spike tests skip without private data
cd src-tauri && cargo fmt          # CI runs cargo fmt --check and clippy -D warnings
cd app && npx tauri build --no-bundle   # standalone exe -> src-tauri/target/release/app.exe
```
First-time native setup (vcpkg+libxml2, libclang, local `.cargo/config.toml`) is in `app/README.md`.

### CLI validation (Linux/macOS/WSL)
```bash
./scripts/validate.sh file.xml                           # Validate single file
./scripts/validate.sh path/to/folder/                    # Validate all XMLs in folder
./scripts/validate.sh --export report.txt --csv report.csv *.xml   # Reports (all errors per file)
./scripts/validate_all.sh to_check analysis              # Batch validate, write CSV report
./scripts/rename_xml_by_date_company_format.sh to_check analysis  # Rename by date/company/format
bash scripts/validate.test.sh                            # Tests for the scripts (needs xmllint + rg)
```

Prerequisites: `bash`, `xmllint` (always run with `--nonet`), `rg` (ripgrep, for validate_all.sh and the rename scripts; they stop with a clear message without it). WSL is not installed on this Windows machine, so the scripts and `scripts/validate.test.sh` are not run locally; their tests run only in CI (the ubuntu PII guard job).

## Architecture

### Tauri/Rust App (`app/`)

Tauri v2 backend (Rust, `src-tauri/`) + Svelte 5/TypeScript/Vite frontend (`src/`).

- **Backend modules** (`src-tauri/src/`):
  - `i18n`: the language of backend texts (see Languages below).
  - `model`: serde DTOs `ValidationResult`/`Status`/`Message` (with an optional `hint`).
  - `schema`: namespace→XSD filename map plus `VARIANTS` (Swiss SPS, DK foreign AXZ, DK urgent euro CCU) for schemas that share the pain.001.001.09 namespace, picked via `resolve(ns, variant)`.
  - `formatting`: the meaning-preserving pretty-printer used for both the viewer and validation, so line numbers match. Leaf text stays verbatim; it rejects DOCTYPE, unclosed elements and non-UTF-8.
  - `validator`: `detect_namespace`, `detect_variant` (Swiss by debtor IBAN, else the DK subset from currency/ChrgBr/SvcLvl), and `Validator`.
    - If the guessed DK subset fails but another DK subset of the namespace accepts the file, that one is used (`dk_candidates`).
    - Strict parse via `xmlCtxtReadMemory` (no recover, NONET, BIG_LINES).
    - `xmlSchemaValidateDoc` called directly, because the crate's wrapper panics.
    - A per-run schema cache, loaded from `app_data_dir()/schemas/`.
  - `messages`: strips `{namespace}` prefixes and adds plain-language hints.
  - `plausibility`: warnings after XSD validation:
    - NbOfTxs/CtrlSum vs. the actual transactions
    - IBAN mod-97
    - past dates (DK `1999-01-01` = as soon as possible)
    - duplicate EndToEndId
    - `DtOfSgntr` after the collection date, in the future or before 1960 (pain.008)
  - `rules`: DK usage rules (Anlage 3, column "EPC-/DK-Regeln") the XSD can't express, reported as **errors** (status Invalid); called from `plausibility::check`. Only for SEPA pain.001 (DK subset Standard) and pain.008, never Swiss (`is_swiss`). Covers: character set, namespace prefixes, slashes in IDs, LclInstrm, SvcLvl, CORE/B2B mixing, PmtTpInf/CdtrSchmeId on exactly one level, CI check digits, AmdmntInd without details, debtor address outside EU/EEA, `OrgnlDbtrAgt` together with `OrgnlDbtrAcct` in `AmdmntInfDtls`, party names over 70 characters, amounts (2 decimals, 0.01–999999999.99, EUR for pain.008), postal addresses (TwnNm + Ctry, at most 2 AdrLine; only ISO 2019 versions), remittance information (one Ustrd or Strd, CdtrRefInf/SCOR only, 140 characters; RF check digits as a warning), UltmtDbtr/UltmtCdtr/ChrgBr on one level, ChrgBr SLEV for pain.008, the CI scheme name SEPA, accounts as IBAN (no `Othr`), agents without a BIC as `NOTPROVIDED` (pain.001 `CdtrAgt`: BIC only), `FinInstnId` of DbtrAgt/CdtrAgt/OrgnlDbtrAgt with a BIC or `Othr` only (no ClrSysMmbId, LEI, Nm, PstlAdr; not both), party identification (`OrgId`: one of AnyBIC/BICOrBEI, LEI, Othr, combinable only for Dbtr/UltmtDbtr; `PrvtId`: DtAndPlcOfBirth or one Othr; unknown ISO scheme codes as a warning) and CtrlSum with 2 decimals. `rules::MessageIds` (held by the `Validator`, so per run) warns when two files share a MsgId and says whether they have the same content. Every finding is reported at its own line, never tallied into "N more" (Leon wants to see every place): the level findings once per offending transaction, findings that can repeat across a file through `Rules::repeat`; the same holds for the past-date and signature-date warnings in `plausibility`. Every finding carries a `Group` (7 groups, switchable in the settings); a new rule must pick one. The DK spec PDFs are in the gitignored `Reference/`.
  - `payments`: the Overview/Remittance summary.
  - `statements`: camt.052/053/054 (Rpt/Stmt/Ntfctn): plausibility (opening + booked entries = CLBD, TxsSummry counts/sums/net) and the statement Overview; entries become Transactions rows with booking date and CRDT/DBIT.
  - `statement_gen`: synthetic camt.053.001.08 statements from a pain.001/pain.008 ("as if the bank had booked it"): one statement per account and booking day, days chained (CLBD → next OPBD), EUR only, bank-side IDs marked `SYNTH-`. Problem files are refused with reasons, never cleaned up.
  - `scanner`: recursive `.xml` expansion.
  - `commands`: the IPC surface:
    - Validation: `start_validation`/`cancel_validation` with `RunState`; `run_batch` survives panics. `start_validation`, `validate_edited` and `save_edited` take optional `disabledRules` (`rules::Group` ids, kebab-case) → `Validator::without_rules` → `plausibility::check_without` → `rules::check_without`. Frontend: `lib/settings.ts` (store persisted in localStorage, all groups on by default; `api.ts` adds it to the calls) and `SettingsDialog.svelte` (Menu → Settings…).
    - Reading: `read_formatted`, `read_payment_summary`.
    - Statements: `preview_statements`, `generate_statements` (writes `<stem>_camt053[_<account tag>]_YYYYMMDD.xml` next to the source (tag = last 4 IBAN chars, longer if two accounts share them; local drives only) via `check_export_path` + `create_new`, `_1`, `_2` on collisions).
    - Writing: `write_text_file` and `save_formatted` (guarded by `check_export_path`).
    - Editing: `validate_edited` (validates the viewer's text in memory and returns it re-indented, so lines match) and `save_edited` (writes `NAME_editN.xml` next to the original with `create_new`, then validates it). Frontend: `lib/drafts.ts` (per-file unsaved edits) and `lib/editing.ts` (Validate/Save copy/Discard).
    - Schemas: `schema_status`, `import_schemas` (ZIP: safe names, 10 MB cap), `open_schema_dir`.
    - Links: `open_url` (https allowlist).
- **Languages (German/English)**: every text the user sees exists in both languages.
  - Frontend: `lib/i18n/` with the catalogs `en.ts` (defines the `Messages` type) and `de.ts` (must have the same shape; `i18n.test.ts` checks completeness). Stores: `languageSetting` (`auto`/`en`/`de`, localStorage), `lang` (`auto` follows `navigator.languages`, English if neither fits) and `t`. Components use `$t.section.key`, modules `get(t)`; helpers called from templates take the messages as a parameter (`statusLabel(r, $t)`) so they follow a switch. A new text goes into both catalogs, never hard-coded into a component. The picker is in `SettingsDialog.svelte`.
  - Backend: `i18n` (`Lang`, a thread-local language set by `i18n::scope(lang)`, `t(en, de)` and `tr!("en {x}", "de {x}", args)`). `api.ts` passes `lang` to every command that produces text; the command sets the scope on the thread that builds the texts (inside `spawn_blocking`, never across an `.await`). New messages, hints and error texts use `t`/`tr!`. Raw libxml2 messages and the content of generated statements stay English.
  - Log messages keep the language of their run; after a switch the settings dialog offers to validate again.
- **Live streaming**: `start_validation` runs on a worker thread (libxml types are not `Send`) and streams `ValidationEvent`s (started/result/finished) over a `tauri::ipc::Channel`. The frontend (`lib/validation.ts`) ignores events from superseded runs. The viewer and summary loads use request tokens (`lib/latest.ts`).
- **Security**: strict CSP in `tauri.conf.json`. Style-src nonces are disabled so CodeMirror's inline styles work.
- **Native build deps** (one-time, documented in `app/README.md`):
  - vcpkg `libxml2[core,zlib]:x64-windows-static-md`. No iconv, to avoid statically linking LGPL libiconv.
  - `libclang` (PyPI wheel) for bindgen.
  - A **gitignored** `src-tauri/.cargo/config.toml` with `[env]` (`VCPKG_ROOT`, `VCPKGRS_TRIPLET`, `LIBCLANG_PATH`).
  - `build.rs` links `bcrypt` (libxml2 ≥ 2.15 needs `BCryptGenRandom`).
  - XSDs are not embedded; they are imported via the **Schemas…** dialog.

## Scope of tests and checks

- After a change, run the tests for the changed part once; run the full suite once at the end.
- Do not re-run passing tests. No benchmarks and no old/new comparisons unless Leon asks.
- Do what was asked. List other findings at the end and leave them alone.
- Exception: validation rules, statement generation and bugs that are hard to reproduce are checked as thoroughly as they need.

## Data Directories (gitignored)

- `xml_schema/`: XSD schemas (not redistributable; download from iso20022.org or ebics.de)
- `to_check/`: XML files sorted into `inbox/`, `valid/`, `invalid/`, `duplicates/`, `archive/`
- `analysis/`: generated CSV/Markdown validation reports

## CI

`.github/workflows/ci.yml` runs on every PR and push to master:
- **PII guard** (ubuntu): `scripts/pii-guard.sh <base>` fails on any `.xml`/`.xsd` outside `app/src-tauri/tests/fixtures/`, including files added and later deleted within the PR. Never commit payment files or ISO/SIX schemas; put synthetic test data in `tests/fixtures/`. The job also runs the Node script tests and `scripts/validate.test.sh`.
- **Build & test** (windows):
  - Frontend: `npm run check`, `npm test`, `npm run build`.
  - Rust: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`.
  - Notices: the freshness check for `THIRD-PARTY-NOTICES.txt`.
  - libxml2 comes from vcpkg pinned to the same commit as the local setup and is cached as a vcpkg binary package. The cache key includes the runner image version (`ImageOS`-`ImageVersion`), because vcpkg only reuses packages built with the same compiler; `release.yml` uses the same key.
- **Release** (`release.yml`, on tag `v*`):
  - `tauri build --no-bundle` + `tauri bundle --no-sign`, then a draft release (via `gh`) with the installer, `.sig`, `latest.json`, the portable exe and the notices. `scripts/release-assets.mjs` patches the NSIS bundle type into app.exe before signing and writes `latest.json`.
  - Authenticode signing is prepared for SignPath (two signing requests: binaries, then installer) and is on only when the repo variable `SIGNPATH_ORGANIZATION_ID` is set. It is currently off: the SignPath Foundation application was declined (2026-11, too little public visibility), so releases are unsigned. Policy: `CODE_SIGNING_POLICY.md`; setup and artifact configurations: `RELEASING.md`.
  - The version has a single source: `"version"` in `app/src-tauri/tauri.conf.json`. Bump it with `node scripts/bump-version.mjs X.Y.Z`.
  - The full procedure, the environment and signing-key handling are in `RELEASING.md`.
- **WinGet** (`winget.yml`, on release `released`): Komac (pinned, checksum checked) opens a PR at microsoft/winget-pkgs that updates `LeonKasdorf.SEPAValidator`. It needs the `WINGET_TOKEN` secret (classic token, `public_repo`) in the `winget` environment.
- **Website** (`pages.yml`, on pushes to master that touch `site/`, the site scripts, the README screenshots or the icon): builds the site with `node scripts/build-site.mjs _site` and publishes it to GitHub Pages at `https://lkasdorf.github.io/SEPA-Validator/` (English) and `/de/` (German).
  - Plain HTML and one stylesheet, no scripts in the pages, nothing loaded from third parties. The generator (`scripts/site-lib.mjs`) has no dependencies.
  - The start pages `site/index.html` and `site/de/index.html` are hand-written and have the same structure; a change to one goes into the other.
  - The help pages (one typical error in a SEPA file each) are generated from `site/articles/<id>.<lang>.html`: a JSON header in an HTML comment (`id`, `lang`, `slug`, `title`, `description`, `heading`, `summary`, `order`), then the body. The generator adds the shared layout, the overview pages (`/help/`, `/de/hilfe/`) and `sitemap.txt`. Every article exists in both languages; the start pages list them by hand. `scripts/site.test.mjs` checks all of that and every internal link.
  - A help page names only checks the released app really makes, quotes the app's messages word for word, and uses invented example data. Statements about bank behaviour need a source in the rules or the app's hints.
  - The build copies `docs/screenshot*.png` and the app icon into `assets/`, so `site/` alone has no images. To preview, build into a folder and open its `index.html`.
  - The sitemap is a generated text file, because the PII guard rejects `.xml`. A new page appears in it by itself; Google and Bing read it from the Search Console and Webmaster Tools.
  - `site/assets/social-preview*.png` (1280x640) are the link preview images of the pages; the English one is also uploaded by hand as the repo's social preview (Settings → General).
- `claude-review` (separate workflow) only posts a review comment; a green check does not always mean it reviewed.

## Conventions

- Commit format: `type(scope): short summary` (e.g., `fix(validator): ...`, `feat(app): ...`, `docs: ...`)
- Shell scripts use `set -euo pipefail` and LF line endings (`.gitattributes`)
- XML file naming: `YYYYMMDD_COMPANY_FORMAT.xml` with `_1`, `_2` on collisions
- Validation reports are kept for traceability; never delete prior timestamped reports

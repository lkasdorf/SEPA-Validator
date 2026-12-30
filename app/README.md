# SEPA Validator: desktop app (Tauri + Rust + Svelte)

A Windows desktop validator for SEPA payment files and bank statements in XML.
It validates against ISO 20022 / GBIC XSD schemas using **libxml2**, adds the
checks a schema can't express, and shows a live, clickable, filterable
validation log. The interface is available in German and English.

- **Backend:** Rust (`src-tauri/`). XSD validation with libxml2 (via the `libxml`
  crate), namespace and variant detection with `quick-xml`. Results stream to the
  UI over a Tauri `ipc::Channel`, so the log fills in live during a run.
- **Frontend:** Svelte 5 + TypeScript + Vite (`src/`), with a CodeMirror 6 XML
  viewer that jumps to the offending line when you click a finding.

What the app does for its users, and how to install a release, is described in
the [main README](../README.md). This file is for building and changing the app.

## Features

- **Validation.** File picker, folder picker or drag & drop (folders are scanned
  recursively). Each file is checked strictly against the XSD for its namespace.
  For pain.001.001.09 the app picks the DK subset (SEPA, urgent euro CCU, foreign
  AXZ) or the Swiss schema from the content.
- **Plausibility checks** as warnings: `NbOfTxs` and `CtrlSum` against the actual
  transactions, IBAN check digits, dates in the past, duplicate EndToEndIds,
  mandate signature dates, the same `MsgId` in two files.
- **DK usage rules** as errors: rules of the German banking industry (DFÜ-Abkommen
  Anlage 3) for SEPA credit transfers and direct debits that the XSD accepts but
  banks reject, for example the character set, slashes in references, CORE and B2B
  in one file, creditor identifier check digits, names over 70 characters and
  addresses without town and country. They come in 7 groups that can be switched
  off under Menu → **Settings…**.
- **Statements.** camt.052, camt.053 and camt.054 are validated and checked for
  consistency (opening balance plus booked entries equals the closing balance, the
  transaction summary matches the entries). **Generate statement…** writes
  synthetic camt.053 statements from a pain.001 or pain.008 file.
- **Overview, Remittance and Transactions tabs** per file, with search, sorting,
  sums per currency, CSV export and, for statements, GVC names from the imported
  DK mapping table.
- **Live log.** Every finding has its own entry with its line; click it to jump
  there. Filter by errors or warnings and search the messages.
- **Edit in the viewer.** Validate the edited text and save it as a copy
  (`NAME_edit1.xml`); the original is never overwritten.
- **German and English.** The interface, the log messages and the exported reports.
  The app follows the display language of Windows; the settings fix it to one.
- **Also:** TXT/CSV export of the results, **Save formatted…**, light/dark theme,
  the **Schemas…** dialog (XSDs and the GVC table) and an auto-updater.

## Prerequisites (Windows)

This app links the native **libxml2** library, so first-time setup needs a few
build tools. After this one-time setup, builds are fast.

1. **Node.js** (18+) and **npm**.
2. **Rust** (stable, MSVC toolchain): https://rustup.rs.
3. **Visual Studio Build Tools 2022** with the C++ workload (provides `link.exe`).
4. **vcpkg + libxml2** (static lib, dynamic-CRT triplet):
   ```sh
   git clone --depth 1 https://github.com/microsoft/vcpkg "%USERPROFILE%\vcpkg"
   "%USERPROFILE%\vcpkg\bootstrap-vcpkg.bat"
   "%USERPROFILE%\vcpkg\vcpkg.exe" install "libxml2[core,zlib]:x64-windows-static-md"
   ```
   (vcpkg downloads its own CMake/Ninja; a system CMake is not required.)
   `[core,zlib]` leaves out the default `iconv` feature, which would statically link
   LGPL libiconv; CI and the release workflow build it the same way. If you installed
   plain `libxml2` earlier: `vcpkg remove libxml2 libiconv` and install again as above.
5. **libclang** (the `libxml` crate runs bindgen). The lightest no-admin option
   is the PyPI wheel:
   ```sh
   pip install libclang -t "%USERPROFILE%\libclang_pkg"
   ```
   This puts `libclang.dll` in `%USERPROFILE%\libclang_pkg\clang\native`.
   (Alternatively install LLVM, which also provides `libclang.dll`.)
6. **XSD schemas:** the ISO 20022 / GBIC `.xsd` files are **not redistributed**
   (download from iso20022.org / ebics.de) and are **not embedded** in the binary.
   After first launch, use the **Schemas…** toolbar button to import them as `.xsd`
   files, a folder or a `.zip`. The app copies them to `app_data_dir()/schemas/`
   and loads them at runtime.

### Local build config (`src-tauri/.cargo/config.toml`)

The build needs to know where vcpkg and libclang live. This is machine-specific,
so it is **gitignored**. Create `app/src-tauri/.cargo/config.toml` yourself:

```toml
[env]
VCPKG_ROOT = "C:/Users/<you>/vcpkg"
VCPKGRS_TRIPLET = "x64-windows-static-md"
LIBCLANG_PATH = "C:/Users/<you>/libclang_pkg/clang/native"
```

(`bcrypt.lib`, which libxml2 ≥ 2.15 needs for `BCryptGenRandom`, is linked
automatically by `src-tauri/build.rs`.)

## Develop & build

```sh
cd app
npm install

# Run in dev (opens the app window with hot reload)
npx tauri dev

# Frontend: type check and unit tests
npm run check
npm test

# Backend: tests, formatting and lints (CI runs fmt --check and clippy -D warnings)
cd src-tauri
cargo test
cargo fmt
cargo clippy --all-targets -- -D warnings
cd ..

# After a dependency change: regenerate the notices (CI checks them)
node scripts/third-party-notices.mjs

# Production build: standalone exe, no installer
npx tauri build --no-bundle
# -> app/src-tauri/target/release/app.exe

# Production build with the NSIS installer
npx tauri build
# -> app/src-tauri/target/release/bundle/
```

The backend unit tests use the committed mini schemas in
`src-tauri/tests/fixtures/` (self-written, not the ISO XSDs). A few tests run
against private local data (`xml_schema/`, `to_check/`) and skip when it is absent.
Never commit payment files or ISO/SIX schemas; CI rejects `.xml` and `.xsd` files
outside `tests/fixtures/`.

How releases are built is described in [`RELEASING.md`](../RELEASING.md).

## Architecture notes

Backend (`src-tauri/src/`):

- `model.rs`: the serde DTOs `ValidationResult`, `Status` and `Message` (with an
  optional `hint`).
- `schema.rs`: the namespace → XSD filename map, plus the variants that share the
  pain.001.001.09 namespace (Swiss SPS, DK foreign AXZ, DK urgent euro CCU).
  Nothing is embedded.
- `formatting.rs`: the pretty-printer used for both the viewer and validation, so
  line numbers match. Values stay verbatim.
- `validator.rs`: `detect_namespace`, `detect_variant` and the `Validator` with a
  per-run schema cache. Strict parse (no recovery, no network), then
  `xmlSchemaValidateDoc`.
- `messages.rs`: turns libxml2 errors into readable messages with hints.
- `plausibility.rs`: the warnings after XSD validation.
- `rules.rs`: the DK usage rules, reported as errors. Every finding belongs to a
  `Group` that the settings can switch off.
- `statements.rs`: plausibility and the overview for camt.052/053/054.
- `statement_gen.rs`: synthetic camt.053 statements from a payment file.
- `payments.rs`: the Overview, Remittance and Transactions data.
- `gvc.rs`: the DK GVC mapping table (`.xlsx`) for the GVC names.
- `i18n.rs`: the language of backend texts (`t(en, de)`, `tr!`), set per command.
- `scanner.rs`: recursively expands files and folders to `.xml` paths.
- `commands.rs`: the IPC surface. `start_validation` streams `ValidationEvent`s
  over a Channel from a worker thread (libxml types are not `Send`). The other
  commands read (`read_formatted`, `read_payment_summary`), edit
  (`validate_edited`, `save_edited`), write (`write_text_file`, `save_formatted`,
  `generate_statements`) and manage schemas (`schema_status`, `import_schemas`).

Frontend (`src/`):

- `lib/api.ts`: typed invoke wrappers; adds the language and the disabled rule
  groups to the calls.
- `lib/validation.ts`, `lib/stores.ts`: the run and its results. Events from
  superseded runs are ignored.
- `lib/i18n/`: the catalogs `en.ts` and `de.ts`, which must have the same shape
  (a test checks this), and the language stores. A new text goes into both
  catalogs, never into a component.
- `lib/settings.ts`: the switched-off rule groups, kept in localStorage.
- `lib/*.svelte`: the components, for example `Toolbar`, `FileList`, `CodeViewer`,
  `LogPanel`, `SummaryView`, `TransactionsView`, `SettingsDialog`, `SchemaDialog`
  and `StatementDialog`.

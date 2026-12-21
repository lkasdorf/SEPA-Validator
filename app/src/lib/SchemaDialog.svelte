<script lang="ts">
  import { onMount } from "svelte";
  import { open as openDialog } from "@tauri-apps/plugin-dialog";
  import { schemaStatus, importSchemas, openSchemaDir, openUrl, gvcStatus } from "./api";
  import { schemaDialogOpen } from "./stores";
  import type { GvcInfo, SchemaInfo } from "./types";
  import { t } from "./i18n";

  let rows: SchemaInfo[] = [];
  let gvc: GvcInfo | null = null;
  let busy = false;
  let note = "";

  onMount(refresh);

  async function refresh() {
    try {
      rows = await schemaStatus();
      gvc = await gvcStatus();
    } catch {
      note = $t.schemaDialog.statusFailed;
    }
  }

  async function importFiles() {
    const sel = await openDialog({ multiple: true, filters: [{ name: "XSD/ZIP/XLSX", extensions: ["xsd", "zip", "xlsx"] }] });
    if (!sel) return;
    await runImport(Array.isArray(sel) ? sel : [sel]);
  }

  async function importFolder() {
    const sel = await openDialog({ directory: true });
    if (!sel) return;
    await runImport([sel as string]);
  }

  async function runImport(paths: string[]) {
    busy = true;
    note = "";
    try {
      const r = await importSchemas(paths);
      note = $t.schemaDialog.imported(r.imported, r.gvcCodes ?? 0, r.skipped.length);
      await refresh();
    } catch {
      note = $t.schemaDialog.importFailed;
    }
    busy = false;
  }

  function close() {
    schemaDialogOpen.set(false);
  }

  async function openFolder() {
    try {
      await openSchemaDir();
    } catch {
      note = $t.schemaDialog.openFolderFailed;
    }
  }

  const DOWNLOAD_URL_DE = "https://www.ebics.de/de/datenformate";
  const DOWNLOAD_URL_CH =
    "https://www.six-group.com/en/products-services/banking-services/payment-standardization/standards/iso-20022.html";
  async function download(url: string) {
    try {
      await openUrl(url);
    } catch {
      note = $t.schemaDialog.downloadFailed;
    }
  }
</script>

<!-- svelte-ignore a11y_click_events_have_key_events a11y_no_static_element_interactions -->
<div class="overlay" on:click|self={close}>
  <div class="dialog" role="dialog" aria-modal="true" aria-label={$t.schemaDialog.title}>
    <header>
      <strong>{$t.schemaDialog.title}</strong>
      <button class="x" on:click={close} aria-label={$t.common.close}>✕</button>
    </header>
    <p class="hint">{$t.schemaDialog.hint}</p>
    <div class="tablewrap">
      <table>
        <thead><tr><th>{$t.schemaDialog.namespace}</th><th>{$t.schemaDialog.file}</th><th>{$t.schemaDialog.status}</th></tr></thead>
        <tbody>
          {#each rows as r}
            <tr>
              <td class="ns mono">{r.namespace}</td>
              <td class="mono">{r.filename}</td>
              <td class={r.present ? "ok" : "missing"}>{r.present ? $t.schemaDialog.present : $t.schemaDialog.missing}</td>
            </tr>
          {/each}
        </tbody>
      </table>
    </div>
    <p class="gvc">
      {#if gvc}
        <span class="ok">✓</span> {$t.schemaDialog.gvcPresent(gvc.codes)} <span class="mono">{gvc.source}</span>
      {:else}
        <span class="missing">✗</span> {$t.schemaDialog.gvcMissing}
      {/if}
    </p>
    {#if note}<p class="note">{note}</p>{/if}
    <footer>
      <button class="btn btn--ghost" on:click={() => download(DOWNLOAD_URL_DE)}>{$t.schemaDialog.downloadDe}</button>
      <button class="btn btn--ghost" on:click={() => download(DOWNLOAD_URL_CH)}>{$t.schemaDialog.downloadCh}</button>
      <button class="btn btn--primary" on:click={importFiles} disabled={busy}>{$t.schemaDialog.importFiles}</button>
      <button class="btn btn--primary" on:click={importFolder} disabled={busy}>{$t.schemaDialog.importFolder}</button>
      <button class="btn btn--ghost" on:click={openFolder}>{$t.schemaDialog.openFolder}</button>
      <button class="btn btn--ghost close" on:click={close}>{$t.common.close}</button>
    </footer>
  </div>
</div>

<style>
  .overlay {
    position: fixed;
    inset: 0;
    background: rgba(0, 0, 0, 0.45);
    display: flex;
    align-items: center;
    justify-content: center;
    z-index: 50;
  }
  .dialog {
    background: var(--panel);
    color: var(--fg);
    border: 1px solid var(--border);
    border-radius: 8px;
    width: min(720px, 92vw);
    max-height: 86vh;
    display: flex;
    flex-direction: column;
    padding: 14px 16px;
    box-shadow: 0 10px 40px rgba(0, 0, 0, 0.4);
  }
  header { display: flex; align-items: center; justify-content: space-between; }
  header .x { background: transparent; border: none; color: var(--fg); cursor: pointer; font-size: 16px; }
  .hint { opacity: 0.8; font-size: 12px; margin: 6px 0 10px; }
  .tablewrap { overflow: auto; min-height: 0; }
  table { border-collapse: collapse; width: 100%; font-size: 12px; }
  th, td { text-align: left; padding: 4px 8px; border-bottom: 1px solid var(--border); }
  td.ns { word-break: break-all; }
  td.ok, .gvc .ok { color: var(--ok); }
  td.missing, .gvc .missing { color: var(--err); }
  .gvc { font-size: 12px; margin: 8px 0 0; }
  .note { font-size: 12px; margin: 8px 0 0; }
  footer { display: flex; gap: var(--sp-2); margin-top: var(--sp-3); }
  footer .close { margin-left: auto; }
</style>

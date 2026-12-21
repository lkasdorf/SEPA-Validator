<script lang="ts">
  import { selectedResult } from "./stores";
  import { paymentSummary } from "./paymentSummary";
  import { exportRemittanceCsv } from "./export";
  import { t } from "./i18n";
  $: ps = $paymentSummary;

  async function doExport() {
    if (ps.path !== $selectedResult?.path) return; // still showing another file's data
    const tx = ps.data?.transactions ?? [];
    if (!tx.length) return;
    try {
      await exportRemittanceCsv(tx, $selectedResult?.file ?? "file");
    } catch (e) {
      console.error("Remittance export failed:", e);
    }
  }
</script>

<div class="summary">
  {#if !$selectedResult}
    <p class="muted">{$t.common.noFileSelected}</p>
  {:else if ps.path !== $selectedResult.path}
    <p class="muted">{$t.common.loading}</p>
  {:else if ps.state === "error"}
    <p class="muted">{$t.common.notXml}</p>
  {:else if ps.state === "ready" && ps.data}
    {@const data = ps.data}
    {@const total = data.transactions.length}
    {@const missing = data.transactions.filter((tx) => tx.ustrd == null).length}
    {#if total === 0}
      <p class="muted">{$t.common.noTransactions}</p>
    {:else}
      {#if missing > 0}
        <p class="warn-banner">{$t.remittance.missing(missing, total)}</p>
      {/if}
      <div class="rmt-toolbar">
        <button class="btn btn--primary" on:click={doExport}>{$t.common.exportCsv}</button>
      </div>
      <table>
        <thead><tr><th>#</th><th>{$t.remittance.origin}</th><th>{$t.common.remittanceInfo}</th></tr></thead>
        <tbody>
          {#each data.transactions as tx, i}
            <tr>
              <td>{i + 1}</td>
              <td class="mono">{tx.instrId ?? tx.endToEndId ?? "—"}</td>
              <td class={tx.ustrd == null ? "missing" : ""}>{tx.ustrd ?? $t.remittance.none}</td>
            </tr>
          {/each}
        </tbody>
      </table>
    {/if}
  {:else}
    <p class="muted">{$t.common.loading}</p>
  {/if}
</div>

<style>
  .summary { padding: var(--sp-3) var(--sp-4); }
  .muted { color: var(--muted); font-style: italic; }
  .warn-banner {
    background: color-mix(in srgb, var(--err) 12%, transparent);
    color: var(--err);
    border: 1px solid var(--err);
    border-radius: var(--radius);
    padding: var(--sp-2) var(--sp-3);
    font-size: 12px;
    margin: 0 0 var(--sp-3);
  }
  .rmt-toolbar { margin: 0 0 var(--sp-2); }
  table { border-collapse: collapse; width: 100%; font-size: 12px; }
  th, td { text-align: left; padding: var(--sp-1) var(--sp-2); border-bottom: 1px solid var(--border); vertical-align: top; }
  th { font-weight: 600; }
  td { word-break: break-word; white-space: pre-wrap; }
  td.missing { color: var(--err); font-style: italic; }
</style>

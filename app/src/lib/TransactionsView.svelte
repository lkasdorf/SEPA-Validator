<script lang="ts">
  import { selectedResult } from "./stores";
  import { paymentSummary } from "./paymentSummary";
  import { exportTransactionsCsv } from "./export";
  import { isDirectDebit, isStatement, signedAmount } from "./types";
  import { visibleRange } from "./virtualRows";
  import { filterIndices, searchIndex } from "./transactionFilter";
  import { sortIndices, type SortDir, type SortKey } from "./transactionSort";
  import { formatSums, sumAmounts } from "./amounts";
  import IbanCheckButton from "./IbanCheckButton.svelte";
  import EntryDetails from "./EntryDetails.svelte";
  import { t } from "./i18n";

  // Statement entry whose details are open (index into rows).
  let detailIndex: number | null = null;
  $: if (ps.path !== shownPath) detailIndex = null;

  // Rows have a fixed height and only the visible window (plus overscan) is
  // rendered, so files with tens of thousands of transactions stay responsive.
  const ROW = 26;

  $: ps = $paymentSummary;
  $: ready = !!$selectedResult && ps.path === $selectedResult.path && ps.state === "ready" && !!ps.data;
  $: rows = ready ? ps.data!.transactions : [];
  $: dd = ready ? isDirectDebit(ps.data!) : false;
  $: stmt = ready ? isStatement(ps.data!) : false;

  // Sorting reorders all rows once per click; the search then keeps that
  // order. `order` holds the indices of the rows to show.
  let sortKey: SortKey = "index";
  let sortDir: SortDir = "asc";
  $: sorted = sortIndices(rows, sortKey, sortDir);

  // Search: the index is built once per file.
  let query = "";
  $: index = searchIndex(rows);
  $: order = filterIndices(index, query, sorted);
  $: filtered = query.trim() !== "";

  // Exact sums per currency: of the whole file and of what is shown.
  $: total = sumAmounts(rows, rows.keys());
  $: shown = filtered ? sumAmounts(rows, order) : total;

  $: columns = [
    { key: "index", label: "#" },
    ...(stmt ? [{ key: "bookingDate", label: $t.common.bookingDate }] : []),
    { key: "name", label: stmt ? $t.common.counterparty : $t.common.name },
    { key: "iban", label: "IBAN" },
    { key: "amount", label: $t.common.amount, num: true },
    ...(stmt
      ? [
          { key: "gvc", label: "GVC" },
          { key: "isoTxCode", label: $t.common.isoCode },
        ]
      : []),
    { key: "ustrd", label: $t.common.remittanceInfo },
    ...(dd
      ? [
          { key: "mandateId", label: $t.common.mandateId },
          { key: "signatureDate", label: $t.common.signatureDate },
        ]
      : []),
  ] as { key: SortKey; label: string; num?: boolean }[];

  /** Click cycles ascending → descending → file order. */
  function sortBy(key: SortKey) {
    if (key !== sortKey) [sortKey, sortDir] = [key, "asc"];
    else if (sortDir === "asc") sortDir = "desc";
    else [sortKey, sortDir] = ["index", "asc"];
    toTop();
  }

  let toolbarHeight = 40;

  let scroller: HTMLDivElement | undefined;
  let scrollTop = 0;
  let viewHeight = 600;
  $: range = visibleRange(scrollTop, viewHeight, ROW, order.length);

  function toTop() {
    scrollTop = 0;
    if (scroller) scroller.scrollTop = 0;
  }

  // A new file starts at the top.
  let shownPath = "";
  $: if (ps.path !== shownPath) {
    shownPath = ps.path;
    toTop();
  }

  function onSearchKey(e: KeyboardEvent) {
    if (e.key === "Escape" && query) {
      query = "";
      toTop();
    }
  }

  async function doExport() {
    if (!ready || !order.length) return; // still showing another file's data
    try {
      // Exports what is shown, in the shown order, with each row's position in the file.
      await exportTransactionsCsv(order.map((i) => rows[i]), dd, $selectedResult?.file ?? "file", order.map((i) => i + 1));
    } catch (e) {
      console.error("Transactions export failed:", e);
    }
  }
</script>

<div class="summary" style="--tx-toolbar-h: {toolbarHeight}px" bind:this={scroller} bind:clientHeight={viewHeight} on:scroll={() => (scrollTop = scroller?.scrollTop ?? 0)}>
  {#if !$selectedResult}
    <p class="muted">{$t.common.noFileSelected}</p>
  {:else if ps.path !== $selectedResult.path}
    <p class="muted">{$t.common.loading}</p>
  {:else if ps.state === "error"}
    <p class="muted">{$t.common.notXml}</p>
  {:else if ready}
    {#if rows.length === 0}
      <p class="muted">{$t.common.noTransactions}</p>
    {:else}
      <div class="tx-toolbar" bind:clientHeight={toolbarHeight}>
        <input
          class="search"
          type="search"
          placeholder={dd ? $t.transactions.searchPlaceholderDd : $t.transactions.searchPlaceholder}
          aria-label={$t.transactions.searchLabel}
          bind:value={query}
          on:input={toTop}
          on:keydown={onSearchKey}
        />
        <button class="btn btn--primary" on:click={doExport} disabled={!order.length}>{$t.common.exportCsv}</button>
        <span class="count">
          {filtered ? $t.transactions.countFiltered(order.length, rows.length) : $t.transactions.count(rows.length)}
        </span>
        <span class="sum">
          {$t.transactions.sum} <strong class="mono">{formatSums(shown.sums)}</strong>
          {#if filtered}<span class="count">{$t.transactions.of} <span class="mono">{formatSums(total.sums)}</span></span>{/if}
          {#if shown.skipped > 0}<span class="count">{$t.transactions.withoutAmount(shown.skipped)}</span>{/if}
        </span>
      </div>
      <table class:dd class:stmt>
        <colgroup>
          <col class="c-no" />{#if stmt}<col class="c-date" />{/if}<col class="c-name" /><col class="c-iban" /><col class="c-amt" />{#if stmt}<col class="c-gvc" /><col class="c-iso" />{/if}<col class="c-rmt" />
          {#if dd}<col class="c-mndt" /><col class="c-date" />{/if}
        </colgroup>
        <thead>
          <tr>
            {#each columns as c (c.key)}
              {@const active = sortKey === c.key && !(c.key === "index" && sortDir === "asc")}
              <th class:num={c.num} aria-sort={sortKey === c.key ? (sortDir === "asc" ? "ascending" : "descending") : "none"}>
                <button class="sort" class:active on:click={() => sortBy(c.key)} title={$t.transactions.sortBy(c.label)}>
                  {c.label}<span class="arrow" aria-hidden="true">{active ? (sortDir === "asc" ? "▲" : "▼") : ""}</span>
                </button>
              </th>
            {/each}
          </tr>
        </thead>
        <tbody>
          {#if range.start > 0}<tr class="spacer" style="height: {range.start * ROW}px"><td colspan={columns.length}></td></tr>{/if}
          {#each order.slice(range.start, range.end) as i (i)}
            {@const tx = rows[i]}
            {@const rmt = tx.ustrd?.replace(/\r?\n/g, " ")}
            <tr
              style="height: {ROW}px"
              class:clickable={stmt}
              on:click={() => { if (stmt) detailIndex = i; }}
              on:keydown={(e) => { if (stmt && (e.key === "Enter" || e.key === " ")) { e.preventDefault(); detailIndex = i; } }}
              tabindex={stmt ? 0 : -1}
              title={stmt ? $t.entry.showDetails : undefined}
            >
              <td>{i + 1}</td>
              {#if stmt}<td class="mono">{tx.bookingDate ?? "—"}</td>{/if}
              <td title={tx.name ?? ""}>{tx.name ?? "—"}</td>
              <td class="mono">{tx.iban ?? "—"}<IbanCheckButton iban={tx.iban} /></td>
              <td class="mono num">{tx.amount != null ? `${signedAmount(tx)} ${tx.currency ?? ""}` : "—"}</td>
              {#if stmt}
                <td title={[tx.gvc, tx.gvcText, tx.prtryTxCode && tx.prtryTxCode !== tx.gvc ? `(${tx.prtryTxCode})` : ""].filter(Boolean).join(" ")}>
                  <span class="mono">{tx.gvc ?? tx.prtryTxCode ?? "—"}</span>{#if tx.gvcText}<span class="gvc-text"> {tx.gvcText}</span>{/if}
                </td>
                <td class="mono" title={tx.isoTxCode ?? ""}>{tx.isoTxCode ?? "—"}</td>
              {/if}
              <td title={rmt ?? ""} class:missing={rmt == null}>{rmt ?? "—"}</td>
              {#if dd}
                <td class="mono" title={tx.mandateId ?? ""}>{tx.mandateId ?? "—"}</td>
                <td class="mono">{tx.signatureDate ?? "—"}</td>
              {/if}
            </tr>
          {/each}
          {#if range.end < order.length}<tr class="spacer" style="height: {(order.length - range.end) * ROW}px"><td colspan={columns.length}></td></tr>{/if}
        </tbody>
      </table>
      {#if detailIndex !== null && rows[detailIndex]}
        <EntryDetails entry={rows[detailIndex]} position={detailIndex + 1} on:close={() => (detailIndex = null)} />
      {/if}
      {#if filtered && order.length === 0}
        <p class="muted">{$t.transactions.noMatch(query.trim())}</p>
      {/if}
    {/if}
  {:else}
    <p class="muted">{$t.common.loading}</p>
  {/if}
</div>

<style>
  .summary { padding: var(--sp-3) var(--sp-4); }
  .muted { color: var(--muted); font-style: italic; }
  /* Toolbar and table header stay visible while scrolling; the header sits right below the toolbar. */
  .tx-toolbar {
    display: flex; flex-wrap: wrap; align-items: center; gap: var(--sp-2) var(--sp-3);
    min-height: 40px; padding: var(--sp-1) 0; box-sizing: border-box;
    position: sticky; top: 0; left: 0; z-index: 2; background: var(--panel);
  }
  .count { font-size: 12px; color: var(--muted); }
  .search {
    flex: 0 1 320px; min-width: 160px; font: inherit; font-size: 12px; color: var(--fg);
    background: var(--panel); border: 1px solid var(--border); border-radius: var(--radius);
    padding: var(--sp-1) var(--sp-2);
  }
  /* Fixed layout: column widths must not shift as different rows scroll into view. */
  table { border-collapse: collapse; width: 100%; min-width: 760px; table-layout: fixed; font-size: 12px; }
  table.dd { min-width: 980px; }
  /* Statements add booking date, GVC and ISO columns (902px fixed); leave room for name and remittance info. */
  table.stmt { min-width: 1300px; }
  .c-no { width: 52px; }
  .c-name { width: 22%; }
  .c-iban { width: 210px; }
  .c-amt { width: 120px; }
  .c-gvc { width: 280px; }
  .gvc-text { color: var(--muted); margin-left: 0.5em; }
  .c-iso { width: 136px; }
  .c-mndt { width: 160px; }
  .c-date { width: 104px; }
  th, td {
    text-align: left; padding: 0 var(--sp-2); border-bottom: 1px solid var(--border);
    white-space: nowrap; overflow: hidden; text-overflow: ellipsis; box-sizing: border-box;
  }
  th { font-weight: 600; position: sticky; top: var(--tx-toolbar-h); background: var(--panel); height: 28px; z-index: 1; }
  .num { text-align: right; font-variant-numeric: tabular-nums; }
  .sum { font-size: 12px; display: inline-flex; gap: var(--sp-1); align-items: baseline; flex-wrap: wrap; }
  .sort {
    all: unset; cursor: pointer; display: inline-flex; align-items: center; gap: 2px;
    max-width: 100%; overflow: hidden; text-overflow: ellipsis;
  }
  .sort:hover, .sort.active { color: var(--accent); }
  .sort:focus-visible { outline: 2px solid var(--accent); outline-offset: 1px; }
  th.num .sort { flex-direction: row-reverse; }
  .arrow { font-size: 9px; width: 9px; }
  td.missing { color: var(--muted); }
  tr.spacer td, tr.spacer { border: 0; padding: 0; }
  tr.clickable { cursor: pointer; }
  tr.clickable:hover, tr.clickable:focus-visible { background: color-mix(in srgb, var(--accent) 10%, transparent); outline: none; }
</style>

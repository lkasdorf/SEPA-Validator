<script lang="ts">
  import { selectedResult } from "./stores";
  import { paymentSummary } from "./paymentSummary";
  import IbanCheckButton from "./IbanCheckButton.svelte";
  import { isStatement } from "./types";
  import { balanceLabel, kindLabel } from "./statementLabels";
  import { t } from "./i18n";
  $: ps = $paymentSummary;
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
    {#if data.creditor}
      <h3>{$t.summary.creditor}</h3>
      <dl class="cdtr">
        <dt>{$t.common.name}</dt><dd>{data.creditor.name ?? "—"}</dd>
        <dt>IBAN</dt><dd class="mono">{data.creditor.iban ?? "—"}<IbanCheckButton iban={data.creditor.iban} /></dd>
        <dt>BIC</dt><dd class="mono">{data.creditor.bic ?? "—"}</dd>
        <dt>{$t.summary.creditorId}</dt><dd class="mono">{data.creditor.creditorId ?? "—"}</dd>
      </dl>
    {/if}
    {#if data.debtor}
      <h3>{$t.summary.debtor}</h3>
      <dl class="cdtr">
        <dt>{$t.common.name}</dt><dd>{data.debtor.name ?? "—"}</dd>
        <dt>IBAN</dt><dd class="mono">{data.debtor.iban ?? "—"}<IbanCheckButton iban={data.debtor.iban} /></dd>
        <dt>BIC</dt><dd class="mono">{data.debtor.bic ?? "—"}</dd>
      </dl>
    {/if}
    {#if isStatement(data)}
      {#each data.statements ?? [] as s, i}
        <h3>{kindLabel(s.kind, $t)} {data.statements && data.statements.length > 1 ? i + 1 : ""} · {data.messageType}</h3>
        <dl class="cdtr">
          <dt>{$t.summary.account}</dt><dd class="mono">{s.iban ?? "—"}<IbanCheckButton iban={s.iban} />{s.currency ? ` · ${s.currency}` : ""}</dd>
          {#if s.owner}<dt>{$t.summary.owner}</dt><dd>{s.owner}</dd>{/if}
          {#if s.bic}<dt>{$t.summary.bank}</dt><dd class="mono">{s.bic}</dd>{/if}
          <dt>Id</dt><dd class="mono">{s.id ?? "—"}</dd>
          <dt>{$t.summary.sequenceNo}</dt><dd class="mono">{s.electronicSeqNb ?? "—"}{s.legalSeqNb ? $t.summary.legalSeq(s.legalSeqNb) : ""}</dd>
          <dt>{$t.summary.period}</dt><dd class="mono">{s.from ?? "—"} – {s.to ?? "—"}</dd>
          <dt>{$t.summary.entries}</dt>
          <dd class="mono">{s.entryCount} · {$t.summary.credits} {s.creditCount} = {s.creditSum} · {$t.summary.debits} {s.debitCount} = {s.debitCount > 0 ? "-" : ""}{s.debitSum}</dd>
        </dl>
        {#if s.balances.length > 0}
          <table>
            <thead><tr><th>{$t.summary.balance}</th><th>{$t.common.amount}</th><th>{$t.common.date}</th></tr></thead>
            <tbody>
              {#each s.balances as b}
                <tr>
                  <td title={balanceLabel(b.code, $t)}>{b.code ?? "—"}</td>
                  <td>{b.amount ?? "—"} {b.currency ?? ""}</td>
                  <td>{b.date ?? "—"}</td>
                </tr>
              {/each}
            </tbody>
          </table>
        {/if}
      {:else}
        <p class="muted">{$t.summary.noStatements}</p>
      {/each}
    {:else}
    <h3>
      {$t.summary.pmtInfBlocks(data.pmtInfCount)}{data.messageType
        ? ` · ${data.messageType}`
        : ""}
    </h3>
    {#if data.blocks.length === 0}
      <p class="muted">{$t.summary.noBlocks}</p>
    {:else}
      <table>
        <thead>
          <tr>
            <th>#</th><th>NbOfTxs</th><th>CtrlSum</th><th>SvcLvl/Cd</th>
            <th>LclInstrm</th><th>SeqTp</th><th>{$t.common.date}</th>
          </tr>
        </thead>
        <tbody>
          {#each data.blocks as b, i}
            <tr>
              <td>{i + 1}</td>
              <td>{b.nbOfTxs ?? "—"}</td>
              <td>{b.ctrlSum ?? "—"}</td>
              <td>{b.svcLvlCd ?? "—"}</td>
              <td>{b.lclInstrm ?? "—"}</td>
              <td>{b.seqTp ?? "—"}</td>
              <td>{b.reqdDate ?? "—"}</td>
            </tr>
          {/each}
        </tbody>
      </table>
    {/if}
    {/if}
  {:else}
    <p class="muted">{$t.common.loading}</p>
  {/if}
</div>

<style>
  .summary { padding: var(--sp-3) var(--sp-4); }
  .summary h3 { font-size: 13px; margin: var(--sp-4) 0 var(--sp-1); }
  .summary h3:first-child { margin-top: 0; }
  .muted { color: var(--muted); font-style: italic; }
  table { border-collapse: collapse; width: 100%; font-size: 12px; }
  th, td { text-align: left; padding: var(--sp-1) var(--sp-2); border-bottom: 1px solid var(--border); }
  th { font-weight: 600; }
  tbody td { font-family: var(--font-mono); font-variant-numeric: tabular-nums; }
  dl.cdtr { display: grid; grid-template-columns: max-content 1fr; gap: 2px 12px; margin: 0 0 6px; font-size: 12px; }
  dl.cdtr dt { font-weight: 600; }
  dl.cdtr dd { margin: 0; word-break: break-word; }
</style>

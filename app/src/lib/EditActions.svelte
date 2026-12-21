<script lang="ts">
  import { selectedDraft } from "./drafts";
  import { validateDraft, saveDraft, discardDraft, editBusy, editNote } from "./editing";
  import { t } from "./i18n";
</script>

{#if $selectedDraft}
  <span class="modified" title={$t.edit.modifiedTitle}>{$t.edit.modified}</span>
  <button class="btn btn--primary" on:click={validateDraft} disabled={$editBusy}
          title={$t.edit.validateTitle}>{$t.edit.validate}</button>
  <button class="btn btn--ghost" on:click={saveDraft} disabled={$editBusy}
          title={$t.edit.saveCopyTitle}>{$t.edit.saveCopy}</button>
  <button class="btn btn--ghost" on:click={discardDraft} disabled={$editBusy}
          title={$t.edit.discardTitle}>{$t.edit.discard}</button>
{/if}
{#if $editNote}
  <span class="note" class:failed={$editNote.failed} role="status" aria-live="polite">{$editNote.text}</span>
{/if}

<style>
  .modified { font-size: 12px; font-weight: 600; color: var(--warn); white-space: nowrap; }
  .note { font-size: 11px; color: var(--ok); }
  .note.failed { color: var(--err); }
</style>

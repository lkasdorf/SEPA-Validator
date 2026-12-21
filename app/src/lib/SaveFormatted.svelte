<script lang="ts">
  import { save } from "@tauri-apps/plugin-dialog";
  import { selectedResult } from "./stores";
  import { selectedDraft } from "./drafts";
  import { saveFormatted } from "./api";
  import { formattedCopyPath } from "./viewer";
  import { t } from "./i18n";

  let note = "";
  let failed = false;
  let timer: ReturnType<typeof setTimeout> | undefined;

  function show(text: string, isError: boolean) {
    note = text;
    failed = isError;
    clearTimeout(timer);
    timer = setTimeout(() => (note = ""), isError ? 8000 : 3000);
  }

  async function saveCopy() {
    const source = $selectedResult?.path;
    if (!source) return;
    const target = await save({
      defaultPath: formattedCopyPath(source),
      filters: [{ name: "XML", extensions: ["xml"] }],
    });
    if (!target) return;
    try {
      await saveFormatted(source, target);
      show($t.edit.saved(target.split(/[\\/]/).pop() ?? target), false);
    } catch (e) {
      show(String(e), true);
    }
  }
</script>

<!-- It formats the file on disk, so it would silently drop unsaved edits. -->
<button class="btn btn--ghost" on:click={saveCopy} disabled={!$selectedResult || !!$selectedDraft}
        title={$selectedDraft ? $t.edit.saveFormattedUnsaved : $t.edit.saveFormattedTitle}>{$t.edit.saveFormatted}</button>
<span class="note" class:failed role="status" aria-live="polite">{note}</span>

<style>
  .note { font-size: 11px; color: var(--ok); }
  .note.failed { color: var(--err); }
</style>

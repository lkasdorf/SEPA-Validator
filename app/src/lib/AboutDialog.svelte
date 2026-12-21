<script lang="ts">
  import { onMount } from "svelte";
  import { getVersion } from "@tauri-apps/api/app";
  import { openUrl } from "./api";
  import { aboutDialogOpen, aboutTab } from "./stores";
  import { t } from "./i18n";

  const REPO = "https://github.com/lkasdorf/SEPA-Validator";

  let version = "";
  onMount(async () => {
    try { version = await getVersion(); } catch { version = "?"; }
  });

  function close() { aboutDialogOpen.set(false); }
  function link(url: string) { void openUrl(url).catch(() => {}); }

  $: licenses = [
    ["Tauri", "MIT / Apache-2.0"],
    ["Svelte", "MIT"],
    ["CodeMirror 6 / Lezer", "MIT"],
    [`libxml2 (${$t.about.staticallyLinked})`, "MIT"],
    [`zlib (${$t.about.staticallyLinked})`, "Zlib"],
    [$t.about.rustCrates, `${$t.about.mostly} MIT / Apache-2.0`],
  ] as [string, string][];

  // The full notices (~230 KB) are loaded only when asked for.
  let notices = "";
  let showNotices = false;
  async function toggleNotices() {
    showNotices = !showNotices;
    if (showNotices && !notices) {
      notices = (await import("../../THIRD-PARTY-NOTICES.txt?raw")).default;
    }
  }
</script>

<!-- svelte-ignore a11y_click_events_have_key_events a11y_no_static_element_interactions -->
<div class="overlay" on:click|self={close}>
  <div class="dialog" role="dialog" aria-modal="true" aria-label={$t.about.label}>
    <header>
      <strong>SEPA Validator</strong>
      <button class="x" on:click={close} aria-label={$t.common.close}>✕</button>
    </header>

    <div class="seg tabs">
      <button class:active={$aboutTab === "about"} on:click={() => aboutTab.set("about")}>{$t.about.tabAbout}</button>
      <button class:active={$aboutTab === "shortcuts"} on:click={() => aboutTab.set("shortcuts")}>{$t.about.tabShortcuts}</button>
      <button class:active={$aboutTab === "licenses"} on:click={() => aboutTab.set("licenses")}>{$t.about.tabLicenses}</button>
      <button class:active={$aboutTab === "privacy"} on:click={() => aboutTab.set("privacy")}>{$t.about.tabPrivacy}</button>
    </div>

    <div class="content">
      {#if $aboutTab === "about"}
        <p class="lead">Version <span class="mono">{version || "…"}</span></p>
        <p>{$t.about.description}</p>
        <p>{$t.about.builtWith}</p>
        <p class="links">
          <button class="linkbtn" on:click={() => link(REPO)}>{$t.about.repository}</button>
          <span>·</span>
          <button class="linkbtn" on:click={() => link(`${REPO}/releases`)}>{$t.about.releases}</button>
        </p>
        <p class="muted">{$t.about.copyright}</p>

      {:else if $aboutTab === "shortcuts"}
        <table>
          <tbody>
            {#each $t.about.shortcuts as [key, what]}
              <tr><td class="mono key">{key}</td><td>{what}</td></tr>
            {/each}
          </tbody>
        </table>

      {:else if $aboutTab === "licenses"}
        <p>{$t.about.licenseBefore}<button class="linkbtn" on:click={() => link(`${REPO}/blob/master/LICENSE`)}>{$t.about.licenseLink}</button>{$t.about.licenseAfter}</p>
        <p class="muted">{$t.about.components}</p>
        <table>
          <tbody>
            {#each licenses as [name, lic]}
              <tr><td>{name}</td><td class="mono">{lic}</td></tr>
            {/each}
          </tbody>
        </table>
        <p>
          <button class="btn btn--ghost" on:click={toggleNotices} aria-expanded={showNotices}>
            {showNotices ? $t.about.hideNotices : $t.about.showNotices}
          </button>
        </p>
        {#if showNotices}
          <!-- Focusable so keyboard users can scroll the long text. -->
          <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
          <pre class="notices" tabindex="0" aria-label={$t.about.noticesLabel}>{notices || $t.common.loading}</pre>
        {/if}
        <!-- Fixed texts of the app with inline emphasis; nothing from a file or the network. -->
        <p class="note">{@html $t.about.schemasNote}</p>

      {:else}
        {#each $t.about.privacy as paragraph}
          <p>{@html paragraph}</p>
        {/each}
      {/if}
    </div>

    <footer>
      <button class="btn btn--ghost close" on:click={close}>{$t.common.close}</button>
    </footer>
  </div>
</div>

<style>
  .overlay {
    position: fixed; inset: 0; z-index: 60;
    background: rgba(0, 0, 0, 0.45);
    display: flex; align-items: center; justify-content: center;
  }
  .dialog {
    background: var(--panel); color: var(--fg);
    border: 1px solid var(--border); border-radius: 8px;
    width: min(560px, 92vw); max-height: 86vh;
    display: flex; flex-direction: column;
    padding: var(--sp-3) var(--sp-4);
    box-shadow: 0 10px 40px rgba(0, 0, 0, 0.4);
  }
  header { display: flex; align-items: center; justify-content: space-between; }
  header .x { background: transparent; border: none; color: var(--fg); cursor: pointer; font-size: 16px; }
  .tabs { margin: var(--sp-3) 0 var(--sp-3); }
  .content { overflow: auto; min-height: 0; font-size: 13px; line-height: 1.5; }
  .content p { margin: 0 0 var(--sp-2); }
  .lead { font-size: 14px; }
  .muted { color: var(--muted); }
  .links { display: flex; gap: var(--sp-2); align-items: center; }
  .linkbtn { background: none; border: none; padding: 0; color: var(--accent); cursor: pointer; font: inherit; text-decoration: underline; }
  table { border-collapse: collapse; width: 100%; font-size: 12px; }
  .notices {
    max-height: 260px; overflow: auto; margin: 0 0 var(--sp-2); padding: var(--sp-2);
    font-family: var(--font-mono); font-size: 11px; line-height: 1.4; white-space: pre-wrap;
    background: var(--bg); border: 1px solid var(--border); border-radius: var(--radius);
  }
  td { text-align: left; padding: var(--sp-1) var(--sp-2); border-bottom: 1px solid var(--border); vertical-align: top; }
  td.key { white-space: nowrap; }
  .note { margin-top: var(--sp-3); font-size: 12px; color: var(--muted); }
  footer { display: flex; margin-top: var(--sp-3); }
  footer .close { margin-left: auto; }
</style>

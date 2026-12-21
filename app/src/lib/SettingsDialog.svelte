<script lang="ts">
  import { disabledRules, RULE_GROUPS, setRuleGroup, settingsDialogOpen } from "./settings";
  import { results, progress } from "./stores";
  import { runValidation } from "./validation";
  import { t, lang, languageSetting, systemLanguage, LANGUAGES, LANGUAGE_NAMES } from "./i18n";

  // The settings as they were when the dialog opened, to offer a new run on
  // changes: the log's messages are written in the language of their run.
  const rulesBefore = JSON.stringify([...$disabledRules].sort());
  const languageBefore = $lang;
  $: changed = JSON.stringify([...$disabledRules].sort()) !== rulesBefore || $lang !== languageBefore;
  $: paths = $results.map((r) => r.path);

  function close() { settingsDialogOpen.set(false); }

  function revalidate() {
    close();
    void runValidation(paths);
  }
</script>

<svelte:window on:keydown={(e) => { if (e.key === "Escape") close(); }} />

<!-- svelte-ignore a11y_click_events_have_key_events a11y_no_static_element_interactions -->
<div class="overlay" on:click|self={close}>
  <div class="dialog" role="dialog" aria-modal="true" aria-labelledby="settings-title">
    <header>
      <strong id="settings-title">{$t.settings.title}</strong>
      <button class="x" on:click={close} aria-label={$t.common.close}>✕</button>
    </header>

    <div class="content">
      <section>
        <h3 id="settings-language">{$t.settings.language}</h3>
        <select aria-labelledby="settings-language" bind:value={$languageSetting}>
          <option value="auto">{$t.settings.languageAuto(LANGUAGE_NAMES[systemLanguage])}</option>
          {#each LANGUAGES as l (l)}
            <option value={l}>{LANGUAGE_NAMES[l]}</option>
          {/each}
        </select>
        <p class="note">{$t.settings.languageNote}</p>
      </section>

      <section>
        <h3>{$t.settings.rules}</h3>
        <p class="muted">{$t.settings.rulesIntro}</p>
        <ul>
          {#each RULE_GROUPS as g (g.id)}
            <li>
              <label>
                <input
                  type="checkbox"
                  checked={!$disabledRules.includes(g.id)}
                  on:change={(e) => setRuleGroup(g.id, e.currentTarget.checked)}
                />
                <span>
                  <span class="label">{$t.settings.groups[g.id].label}</span>
                  <span class="detail">{$t.settings.groups[g.id].detail}</span>
                </span>
              </label>
            </li>
          {/each}
        </ul>
        <p class="note">{$t.settings.rulesNote}</p>
      </section>
    </div>

    <footer>
      {#if changed && paths.length > 0}
        <button class="btn" on:click={revalidate} disabled={$progress.running}>
          {$t.settings.validateAgain(paths.length)}
        </button>
      {/if}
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
  .content { overflow: auto; min-height: 0; font-size: 13px; line-height: 1.5; margin-top: var(--sp-3); }
  section + section { margin-top: var(--sp-4); }
  h3 { margin: 0 0 var(--sp-1); font-size: 13px; }
  select {
    padding: var(--sp-1) var(--sp-2); font: inherit;
    background: var(--bg); color: var(--fg);
    border: 1px solid var(--border); border-radius: var(--radius);
  }
  .content p { margin: 0 0 var(--sp-2); }
  .muted { color: var(--muted); }
  ul { list-style: none; margin: 0; padding: 0; }
  li { border-bottom: 1px solid var(--border); }
  li:last-child { border-bottom: none; }
  label { display: flex; gap: var(--sp-2); align-items: flex-start; padding: var(--sp-2) 0; cursor: pointer; }
  input { margin-top: 3px; }
  .label { display: block; font-weight: 600; }
  .detail { display: block; color: var(--muted); font-size: 12px; }
  .note { margin-top: var(--sp-2); font-size: 12px; color: var(--muted); }
  footer { display: flex; gap: var(--sp-2); margin-top: var(--sp-3); }
  footer .close { margin-left: auto; }
</style>

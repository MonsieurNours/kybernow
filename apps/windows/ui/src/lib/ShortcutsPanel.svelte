<!--
  La liste des raccourcis (docs/link-ui.md, « Raccourcis »), telle que le cœur l'écrit (`shortcuts_sheet`) : son titre,
  sa croix « Fermer les raccourcis », puis ses rubriques dans l'ordre (« Clavier », « Mode immersif », « Partie
  PlayStation »…), chacune avec son en-tête et ses lignes : les touches à gauche dans une étiquette de touche, ce qu'elles
  font à droite, et en petit dessous quand ça marche. Deux colonnes de rubriques quand la place le permet ; la liste
  prend la hauteur de son contenu, bornée par celle qu'on lui laisse, puis défile.

  En session, dans la barre (Bar.svelte), centrée sur l'image ; depuis les réglages de l'app (AppSheet.svelte), centrée
  sur la fenêtre. Ce qui la ferme (Échap, le même raccourci, un clic à côté) est à celui qui la montre.
-->
<script lang="ts">
  import { onMount } from 'svelte'
  import Icon from './Icon.svelte'
  import type { ShortcutSheet } from './api'

  let {
    sheet,
    shortcut = '',
    onclose,
  }: {
    sheet: ShortcutSheet
    /** Le raccourci de la liste (« Ctrl+Alt+Maj+/ ») : la croix le dit, comme celle des statistiques. */
    shortcut?: string
    onclose: () => void
  } = $props()

  let panel: HTMLElement
  const titleId = `shortcuts-title-${Math.random().toString(36).slice(2, 8)}`

  // Le clavier va à la liste dès qu'elle s'ouvre : les flèches la font défiler, Échap la ferme. Après la feuille qui la
  // porte (réglages de l'app), qui retient d'abord où était le focus pour l'y rendre à la fermeture.
  onMount(() => queueMicrotask(() => panel?.focus({ preventScroll: true })))
</script>

<div class="shortcutpanel" class:single={sheet.sections.length < 2} role="dialog" aria-modal="true" aria-labelledby={titleId} tabindex="-1" bind:this={panel}>
  <div class="head">
    <h2 id={titleId}>{sheet.title}</h2>
    <button class="close" aria-label={sheet.close} title={shortcut ? `${sheet.close} (${shortcut})` : sheet.close} onclick={onclose}>
      <Icon name="x" size={14} stroke={2} />
    </button>
  </div>
  <div class="scroll">
    <div class="sections">
      {#each sheet.sections as s (s.id)}
        <section class="section" aria-label={s.title}>
          <div class="eyebrow">{s.title}</div>
          {#if s.note}<p class="note">{s.note}</p>{/if}
          <div class="rows">
            {#each s.rows as r, i (i)}
              <div class="row">
                <span class="keys"><kbd>{r.keys}</kbd></span>
                <span class="what">
                  <span class="action">{r.action}</span>
                  {#if r.when}<span class="when">{r.when}</span>{/if}
                </span>
              </div>
            {/each}
          </div>
        </section>
      {/each}
    </div>
  </div>
</div>

<style>
  .shortcutpanel {
    width: min(820px, 100%);
    max-height: 100%;
    display: flex;
    flex-direction: column;
    border: 1px solid var(--line-2);
    border-radius: 18px;
    background: rgb(9 13 18 / 0.97);
    box-shadow: 0 30px 90px rgb(0 0 0 / 0.55);
    color: var(--text);
    white-space: normal;
    outline: none;
    overflow: hidden;
  }

  /* Une seule rubrique (partie PlayStation) : une colonne, la liste à sa largeur. */
  .shortcutpanel.single {
    width: min(480px, 100%);
  }

  .single .sections {
    columns: 1;
  }

  .head {
    flex: none;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    padding: 18px 18px 10px 24px;
  }

  h2 {
    margin: 0;
    font-size: 18px;
    font-weight: 600;
  }

  .close {
    flex: none;
    width: 30px;
    height: 30px;
    display: grid;
    place-items: center;
    border: 0;
    border-radius: 50%;
    background: rgb(255 255 255 / 0.07);
    color: var(--muted);
  }

  .close:hover {
    color: var(--text);
    background: rgb(255 255 255 / 0.12);
  }

  .scroll {
    min-height: 0;
    overflow-y: auto;
    padding: 4px 24px 22px;
  }

  /* Deux colonnes de rubriques quand la place le permet ; une rubrique n'est jamais coupée entre deux colonnes. */
  .sections {
    columns: 2 330px;
    column-gap: 32px;
  }

  .section {
    break-inside: avoid;
    padding: 12px 0 8px;
  }

  .eyebrow {
    margin-bottom: 6px;
  }

  .note {
    margin: 0 0 10px;
    font-size: 12px;
    line-height: 1.5;
    color: var(--faint);
  }

  /* Les touches à gauche (au plus la moitié de la ligne), ce qu'elles font à droite. */
  .rows {
    display: grid;
    grid-template-columns: fit-content(50%) minmax(0, 1fr);
    gap: 8px 14px;
    align-items: start;
  }

  .row {
    display: contents;
  }

  .keys {
    min-width: 0;
  }

  /* L'étiquette de touche : elle passe à la ligne entre deux mots (« ⊞, ⊞ + touche, Alt+Tab… »), jamais dans un mot. */
  kbd {
    display: inline-block;
    max-width: 100%;
    padding: 2px 7px;
    border: 1px solid rgb(255 255 255 / 0.1);
    border-radius: 5px;
    background: rgb(255 255 255 / 0.08);
    font-family: var(--mono);
    font-size: 11.5px;
    line-height: 1.55;
    color: var(--text);
    overflow-wrap: normal;
    word-break: normal;
  }

  .what {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
    padding-top: 2px;
  }

  .action {
    font-size: 13px;
    line-height: 1.4;
  }

  .when {
    font-size: 11.5px;
    line-height: 1.4;
    color: var(--muted);
  }
</style>

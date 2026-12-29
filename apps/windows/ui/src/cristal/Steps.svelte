<!--
  Les étapes d'une connexion (docs/plongee.md, « Les étapes ») : tout est calculé par `etapes.js`, l'écran
  pose ce qu'il reçoit. La lumière des marques se peint sans passer par Svelte : une image ne redessine
  que les marques, jamais la page.
-->
<script lang="ts">
  import { onMount } from 'svelte'
  import { labelKey, noteKey, paintMark, run, SPOKEN_KEY, stepMark, type Label, type Steps, type View } from '../../../../../brand/v3/produits/web/etapes.js'
  import { tx, type Domain } from '$cristal/texts'

  let {
    steps,
    first,
    onstep,
    onwake,
  }: {
    steps: Steps
    /** Le texte de la première étape quand il change : plusieurs écrans, ordinateur prêté. */
    first?: string
    /** L'étape affichée change : le trait du grand bloc suit. */
    onstep?: (n: number, of: number) => void
    /** Donne de quoi réveiller l'horloge après `steps.at(…)`. */
    onwake?: (wake: () => void) => void
  } = $props()

  const say = (key: string) => {
    const at = key.indexOf(':')
    return tx(key.slice(0, at) as Domain, key.slice(at + 1))
  }
  const text = (l: Label) => (l === 'display' && first ? first : say(labelKey(l)))

  type Line = { state: string; label: Label; note: Label; shown: boolean }
  let lines = $state<Line[]>([])
  let spoken = $state('')
  const marks: SVGSVGElement[] = []
  let list: HTMLOListElement
  let last = ''

  onMount(() => {
    const paint = (v: View) => {
      const now = v.rows.map((r) => ({ state: r.state, label: r.label, note: r.note, shown: r.noteAlpha > 0 }))
      const key = JSON.stringify(now)
      if (key !== last) {
        last = key
        lines = now
        // La ligne d'une étape qui commence : dite une fois ; un redémarrage dit son texte seul.
        const row = v.rows[v.current]
        if (row) spoken = v.restarting ? text(row.label) : say(SPOKEN_KEY).replace('{i}', String(v.current + 1)).replace('{n}', String(v.count)).replace('{t}', text(row.label))
        onstep?.(v.current + 1, v.count)
      }
      v.rows.forEach((r, i) => {
        marks[i] ??= stepMark()
        paintMark(marks[i], r)
        const li = list?.children[i] as HTMLElement | undefined
        if (!li) return
        li.style.setProperty('--now', String(r.now))
        li.style.setProperty('--done', String(r.done))
        li.style.setProperty('--note', String(r.noteAlpha))
      })
    }
    const clock = run(steps, paint)
    onwake?.(clock.wake)
    return () => clock.stop()
  })

  const mark = (el: HTMLElement, i: number) => {
    marks[i] ??= stepMark()
    el.append(marks[i])
  }
</script>

<ol class="steps" bind:this={list}>
  {#each lines as l, i (i)}
    <li aria-current={l.state === 'now' ? 'step' : undefined}>
      <span class="mark" use:mark={i}></span>
      <span class="words"><b>{text(l.label)}</b><small aria-hidden={!l.shown}>{say(noteKey(l.note))}</small></span>
    </li>
  {/each}
</ol>
<p class="kn-sr" role="status">{spoken}</p>

<style>
  .steps {
    --t: 18px;
    --todo: #4d5963;
    --past: #2f3b45;
    position: relative;
    isolation: isolate;
    display: grid;
    width: 25em;
    max-width: 100%;
    margin: 20px 0 16px;
    font-size: var(--t);
  }
  :global([data-theme='dark']) .steps {
    --todo: #a5b3bc;
    --past: #d3dee3;
  }
  /* Un voile doux derrière les mots : ils se lisent sur n'importe quelle image. */
  .steps::before {
    content: '';
    position: absolute;
    z-index: -1;
    top: -2.4em;
    bottom: -1.5em;
    left: -6em;
    width: 27em;
    background: radial-gradient(closest-side, color-mix(in srgb, var(--kn-background) 72%, transparent) 30%, transparent);
    border-radius: 50%;
    filter: blur(10px);
  }
  li {
    --now: 0;
    --done: 0;
    --note: 0;
    display: grid;
    grid-template-columns: 1.3em 1fr;
    column-gap: 0.85em;
    align-content: start;
    height: calc(var(--t) * 2.85);
    color: color-mix(in srgb, var(--kn-text) calc(var(--now) * 100%), color-mix(in srgb, var(--past) calc(var(--done) * 100%), var(--todo)));
  }
  .mark {
    margin-top: 0.06em;
  }
  b {
    display: block;
    line-height: 1.35;
    font-weight: 480;
  }
  li[aria-current] b {
    font-weight: 660;
  }
  small {
    display: block;
    font-size: 0.87em;
    line-height: 1.3;
    color: var(--past);
    opacity: var(--note);
  }
</style>

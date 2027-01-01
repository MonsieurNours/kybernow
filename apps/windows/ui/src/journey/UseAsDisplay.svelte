<!-- « Utiliser cet appareil comme écran » : de quel ordinateur, et de quel côté. -->
<script lang="ts">
  import { untrack } from 'svelte'
  import { Button, Choice, Surface, type Tint } from '$cristal'
  import { BlockThumb } from '$cristal/thumb'
  import { tx } from '$cristal/texts'
  import NearDrawing from './NearDrawing.svelte'

  export type Candidate = { id: string; name: string; tint: Tint; online: boolean }
  let { computers, chosen, from, onpick, onclose }: {
    /** Ceux qui savent le faire ; les éteints se voient sans se choisir. */
    computers: Candidate[]
    chosen: string | null
    from?: () => Element | null | undefined
    onpick: (id: string, place: 'left' | 'right') => void
    onclose: () => void
  } = $props()
  const d = (k: string, v = {}) => tx('link', `titles.useAsDisplay.${k}`, v)
  const KEY = 'kybernow.near.place'
  let open = $state(true)
  let picked = $state(untrack(() => chosen))
  let place = $state<'left' | 'right'>(localStorage.getItem(KEY) === 'left' ? 'left' : 'right')
  const ready = $derived(computers.filter((c) => c.online))
  const current = $derived(ready.find((c) => c.id === picked)?.id ?? ready[0]?.id ?? null)
  let list: HTMLElement | undefined = $state()

  function leave(then?: () => void) {
    if (!open) return
    open = false
    then?.()
    setTimeout(onclose, 380)
  }
  function go() {
    if (!current) return
    const id = current
    localStorage.setItem(KEY, place)
    leave(() => onpick(id, place))
  }
  function key(e: KeyboardEvent) {
    const step = { ArrowDown: 1, ArrowRight: 1, ArrowUp: -1, ArrowLeft: -1 }[e.key]
    if (!step || !ready.length) return
    e.preventDefault()
    const at = ready.findIndex((c) => c.id === current)
    picked = ready[(at + step + ready.length) % ready.length].id
    list?.querySelector<HTMLElement>(`[data-id="${CSS.escape(picked)}"]`)?.focus()
  }
</script>

<Surface {open} onclose={() => leave()} place="dialog" class="near-offer" labelledby="near-offer-t" focus="[aria-checked=true]" {from}>
  <h2 id="near-offer-t">{d('titre')}</h2>
  <p>{d('texte')}</p>
  <h3 id="near-offer-o">{d('ordi')}</h3>
  <!-- svelte-ignore a11y_interactive_supports_focus -->
  <div class="list" role="radiogroup" aria-labelledby="near-offer-o" onkeydown={key} bind:this={list}>
    {#each computers as c (c.id)}
      <button type="button" role="radio" data-id={c.id} aria-checked={c.id === current} tabindex={c.id === current ? 0 : -1} disabled={!c.online} onclick={() => (picked = c.id)}>
        <BlockThumb tint={c.tint} off={!c.online} /><span><b>{c.name}</b><small>{tx('link', `home.states.${c.online ? 'online' : 'offline'}`)}</small></span>
      </button>
    {/each}
  </div>
  <div class="side">
    <NearDrawing {place} />
    <div><Choice label={d('place')} wide options={[{ value: 'left' as const, label: d('cotes.0') }, { value: 'right' as const, label: d('cotes.1') }]} value={place} onpick={(v) => (place = v)} /></div>
  </div>
  <div class="acts">
    <Button kind="primary" size="large" disabled={!current} onclick={go}>{d('add')}</Button>
    <Button size="large" onclick={() => leave()}>{d('annuler')}</Button>
  </div>
</Surface>

<style>
  h2 {
    font-size: 26px;
  }
  p {
    margin-top: 10px;
    color: var(--kn-text-second);
  }
  h3 {
    margin: 22px 0 8px;
    font-size: 15px;
    font-weight: 600;
    font-stretch: 100%;
    letter-spacing: 0;
    color: var(--kn-text-second);
  }
  .list {
    display: grid;
    gap: 6px;
  }
  .list button {
    display: flex;
    align-items: center;
    gap: 14px;
    min-height: 58px;
    padding: 6px 14px 6px 10px;
    border: 0;
    border-radius: 12px;
    background: none;
    box-shadow: inset 0 0 0 1px var(--kn-line);
    font: inherit;
    color: inherit;
    text-align: left;
    cursor: pointer;
  }
  .list button[aria-checked='true'] {
    box-shadow: inset 0 0 0 2px var(--kn-accent);
    background: color-mix(in srgb, var(--kn-accent) 8%, transparent);
  }
  .list button:not(:disabled, [aria-checked='true']):hover {
    background: color-mix(in srgb, var(--kn-text) 6%, transparent);
  }
  .list button:disabled {
    cursor: default;
    opacity: 0.62;
  }
  .list :global(.thumb) {
    font-size: 42px;
  }
  .list span {
    min-width: 0;
  }
  .list b,
  .list small {
    display: block;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .list small {
    font-size: 14.5px;
    color: var(--kn-muted);
  }
  .side {
    display: flex;
    align-items: center;
    gap: 26px;
    margin-top: 22px;
  }
  .side > div {
    flex: 1;
  }
  .acts {
    display: flex;
    gap: 10px;
    margin-top: 26px;
  }
</style>

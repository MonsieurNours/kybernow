<!--
  Une question posée sur place, sous la commande qui l'ouvre, au lieu d'une fenêtre du navigateur. Le focus va
  sur « Annuler », jamais sur ce qui retire ou coupe, et revient à la commande ; Échap annule.
-->
<script lang="ts">
  import { tick, type Snippet } from 'svelte'
  import { Button, Expand } from '$cristal'
  import { a } from './text'

  let {
    open,
    text,
    yes,
    onyes,
    oncancel,
    back,
    busy = false,
    size = 'small',
    class: cls = 'w-dem',
    also,
  }: {
    open: boolean
    text: string
    yes: string
    onyes: () => void
    oncancel: () => void
    /** Où rendre le focus après « Annuler ». */
    back?: () => HTMLElement | null | undefined
    busy?: boolean
    size?: 'small' | 'normal'
    class?: string
    /** Une troisième réponse, entre les deux. */
    also?: Snippet
  } = $props()

  let first: HTMLButtonElement | null = $state(null)
  // La question reste écrite pendant qu'elle se replie.
  let shown = $state('')
  let label = $state('')
  $effect(() => {
    if (!open) return
    shown = text
    label = yes
    tick().then(() => first?.focus({ preventScroll: true }))
    // Dépliée en bas de la fenêtre, la question se montre en entier.
    const timer = setTimeout(() => first?.closest('[role=group]')?.scrollIntoView({ block: 'nearest', behavior: matchMedia('(prefers-reduced-motion: reduce)').matches ? 'auto' : 'smooth' }), 320)
    return () => clearTimeout(timer)
  })
  function cancel() {
    oncancel()
    tick().then(() => back?.()?.focus({ preventScroll: true }))
  }
</script>

<Expand {open}>
  <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
  <div class={cls} role="group" aria-label={shown} onkeydown={(e) => e.key === 'Escape' && (e.stopPropagation(), cancel())}>
    <p>{shown}</p>
    <div class="act"><Button {size} disabled={busy} onclick={onyes}>{label}</Button>{@render also?.()}<Button {size} kind="bare" bind:el={first} onclick={cancel}>{a('common.cancel')}</Button></div>
  </div>
</Expand>

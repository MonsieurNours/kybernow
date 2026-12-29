<!-- Une liste qui naît de son bouton, au-dessus ou au-dessous selon la place. -->
<script lang="ts">
  import type { Snippet } from 'svelte'
  import { Button, Icon, MenuItem, Surface, type IconName } from '$cristal'

  let { label, options, value, onpick, children, class: cls = '', role, on = false, icon }: {
    label: string
    options: string[]
    value: number
    onpick: (i: number) => void
    children: Snippet
    class?: string
    role?: 'radio'
    on?: boolean
    /** Un bouton ordinaire, avec ce picto. */
    icon?: IconName
  } = $props()
  let open = $state(false)
  let el = $state<HTMLButtonElement | null>(null)
</script>

{#if icon}
  <Button size="small" {icon} bind:el aria-haspopup="menu" aria-expanded={open} disabled={!options.length} onclick={() => (open = !open)}>{@render children()}</Button>
{:else}
  <button type="button" class={cls} bind:this={el} {role} aria-checked={role ? on : undefined} aria-haspopup="menu" aria-expanded={open} aria-label={role ? undefined : label} disabled={!options.length} onclick={() => (open = !open)}><span>{@render children()}</span><Icon name="bas" /></button>
{/if}
<Surface {open} onclose={() => (open = false)} role="menu" {label} veil={false} place="menu" from={() => el} style="min-width:{el?.offsetWidth ?? 0}px">
  {#each options as o, i (i)}<MenuItem label={o} checked={i === value} one onpick={() => ((open = false), onpick(i))} />{/each}
</Surface>

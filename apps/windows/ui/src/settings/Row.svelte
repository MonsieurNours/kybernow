<!-- Une ligne de réglage : son nom, ce qu'il fait, sa commande. `next` : ne s'applique qu'à la prochaine connexion. -->
<script lang="ts">
  import type { Snippet } from 'svelte'
  import { Icon, Toggle } from '$cristal'
  import { tx } from '$cristal/texts'
  import { page } from './page.svelte'

  let { id, title, help, on, onchange, large = false, next = false, off = false, state, children, more }: {
    /** Sa clé dans les textes (`setting.<id>`) ; la recherche y mène. */
    id: string
    title?: string
    help?: string
    /** Un interrupteur. */
    on?: boolean
    onchange?: (on: boolean) => void
    large?: boolean
    next?: boolean
    /** Sa commande ne sert à rien pour l'instant. */
    off?: boolean
    state?: string
    children?: Snippet
    more?: Snippet
  } = $props()

  const name = $derived(title ?? tx('settings', `setting.${id}.label`))
  const words = $derived(help ?? page.text(`setting.${id}.help`))
</script>

<li class="rg-l" class:large class:vise={page.aim === id} data-l={id}>
  <div class="rg-txt">
    <h4>{name}</h4>
    {#if words}<p>{words}</p>{/if}
    {#if next}<p class="rg-quand"><Icon name="horloge" />{tx('settings', 'prochaine')}</p>{/if}
  </div>
  <div class="rg-ctl" class:is-off={off} inert={off}>
    {#if onchange}<span class="o-etat">{state ?? tx('settings', on ? 'yes' : 'no')}</span><Toggle label={name} on={!!on} {onchange} />{/if}
    {@render children?.()}
  </div>
  {@render more?.()}
</li>

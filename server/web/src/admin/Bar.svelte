<!-- La barre d'Admin : le nom de l'ordinateur, les cinq espaces, la sortie. Le trait glisse sous l'espace choisi. -->
<script lang="ts">
  import { Button, Logo } from '$cristal'
  import { marker } from '../../../../brand/v3/produits/web/mouvement.js'
  import { href, SPACES, type Space } from './nav.svelte'
  import { a } from './text'

  let { current, computer, onleave }: { current: Space; computer: string; onleave: () => void } = $props()

  let nav: HTMLElement
  function place() {
    const el = nav?.querySelector<HTMLElement>('[aria-current=page]')
    if (el?.offsetWidth) marker(nav, el)
    // Au téléphone la barre défile : l'espace choisi reste en vue.
    if (el && (el.offsetLeft < nav.scrollLeft || el.offsetLeft + el.offsetWidth > nav.scrollLeft + nav.clientWidth)) nav.scrollTo({ left: el.offsetLeft - 20 })
  }
  $effect(() => {
    void current
    void SPACES.map((s) => a(`nav.${s.id}`)).join()
    place()
  })
  $effect(() => {
    const seen = new ResizeObserver(() => {
      nav.querySelector(':scope > .kn-marker')?.remove()
      place()
    })
    // Les onglets aussi : au téléphone la barre défile, et garde sa largeur quand la police arrive après elle.
    for (const el of [nav, ...nav.querySelectorAll('a')]) seen.observe(el)
    return () => seen.disconnect()
  })
</script>

<div class="a-barre w-barre">
  <a class="a-marq" href={href('')}><Logo product="admin" /><span class="kn-second">{computer}</span></a>
  <nav aria-label="KyberNow Admin" bind:this={nav}>
    {#each SPACES as s (s.id)}
      <a href={href(s.path)} aria-current={s.id === current ? 'page' : undefined}>{a(`nav.${s.id}`)}</a>
    {/each}
  </nav>
  <Button kind="bare" size="small" class="w-sort" onclick={onleave}>{a('signOut')}</Button>
</div>

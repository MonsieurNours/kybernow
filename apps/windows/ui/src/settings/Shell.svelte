<!--
  L'ossature des réglages : le rail (recherche, à qui l'on parle, rubriques) et la page. La même pour un ordinateur
  et pour l'app. Changer de rubrique : l'ancienne page part, la neuve arrive du côté où l'on va.
-->
<script lang="ts">
  import { flushSync, onMount, tick, untrack, type Snippet } from 'svelte'
  import { Icon, type IconName, type Tint } from '$cristal'
  import { known, lang, tx, txs } from '$cristal/texts'
  import { cascade, marker, swap } from '../../../../../brand/v3/produits/web/mouvement.js'
  import Caption from '../cristal/Caption.svelte'
  import { page } from './page.svelte'
  import Scope from './Scope.svelte'

  export type Rubric = { id: string; icon: IconName; title: string; locked?: boolean; rows: string[] }
  export type Group = { title?: string; computer?: boolean; rubrics: Rubric[] }

  let { app = false, theme, tint, groups, at = $bindable(), first, head, foot, title, help, scope, tools, body, onback, saved = 0 }: {
    app?: boolean
    theme: string
    tint: Tint
    groups: Group[]
    /** La rubrique ouverte ; `fiche` : celle de la tête, hors de la liste. */
    at: string
    first?: string
    head: Snippet<[(to: string) => void]>
    foot?: Snippet
    title: string
    help: string
    /** Pour qui valent ces réglages : l'ordinateur (vrai), ou cet appareil. */
    scope?: boolean | null
    tools?: Snippet
    body: Snippet
    onback: () => void
    /** Un compteur : « Enregistré » se montre à chaque changement. */
    saved?: number
  } = $props()

  const T = page.text
  let sheet: HTMLElement
  let view: HTMLElement
  let nav: HTMLElement
  let query = $state('')
  let box: HTMLInputElement
  const rubrics = $derived(groups.flatMap((g) => g.rubrics))
  const rank = (id: string) => rubrics.findIndex((r) => r.id === id)

  // ── Changer de page ───────────────────────────────────────────────────────
  const ITEMS = 'header,.rg-verrou,.rg-corps>:not(.rg-ls,.rg-deux,.rg-apps),.rg-corps>.rg-ls>li,.rg-deux>aside,.rg-deux>div>:not(.rg-ls),.rg-deux>div>.rg-ls>li,.rg-apps>*'
  function go(to: string, aim = '') {
    page.aim = aim
    if (to === at) return aim ? reveal(aim) : undefined
    const direction = rank(to) > rank(at) ? 1 : -1
    const inside = view.contains(document.activeElement)
    const from = view.scrollTop
    swap(sheet, () => {
      at = to
      flushSync()
      view.scrollTop = 0
    }, { direction, items: ITEMS })
    // Celle qui part reste où on la lisait ; ses images se copient, un clone de toile est vide.
    const ghost = sheet.querySelector<HTMLElement>(':scope > .kn-ghost')
    if (ghost && from) ghost.style.top = `${-from}px`
    if (aim) reveal(aim)
    else if (inside) view.focus({ preventScroll: true })
  }
  /** Une autre partie de l'app mène à un réglage. */
  export const open = go
  async function reveal(id: string) {
    await tick()
    const row = sheet.querySelector<HTMLElement>(`:scope > :not(.kn-ghost) [data-l="${CSS.escape(id)}"], [data-l="${CSS.escape(id)}"]`)
    if (!row) return
    const k = view.getBoundingClientRect().width / view.offsetWidth || 1
    view.scrollTop += (row.getBoundingClientRect().top - view.getBoundingClientRect().top) / k - 260
    row.querySelector<HTMLElement>('button:not([tabindex="-1"]):not([disabled]), input')?.focus({ preventScroll: true })
  }
  onMount(() => {
    cascade(sheet.querySelectorAll(ITEMS))
    if (page.aim) void reveal(page.aim)
  })

  // ── Chercher ──────────────────────────────────────────────────────────────
  const plain = (s: string) => s.toLowerCase().normalize('NFD').replace(/[\u0300-\u036f]/g, '').replaceAll('’', "'")
  const found = $derived.by(() => {
    void lang()
    const q = plain(query.trim())
    if (!q) return null
    const out: { at: number; id: string; rubric: Rubric }[] = []
    for (const rubric of rubrics)
      for (const id of rubric.rows) {
        const name = plain(T(`setting.${id}.label`))
        const more = plain(`${known('settings', `searchWords.${id}`)} ${txs('settings', `value.${id}`).join(' ')}`)
        const n = name.startsWith(q) ? 0 : name.includes(q) ? 1 : ` ${more}`.includes(` ${q.replace('+', ' ')}`) ? 2 : plain(T(`setting.${id}.help`)).includes(q) ? 3 : 9
        if (n < 9) out.push({ at: n, id, rubric })
      }
    return out.sort((a, b) => a.at - b.at).slice(0, 11)
  })
  const searching = $derived(!!found)
  let was = false
  $effect(() => {
    const on = searching
    untrack(() => {
      if (on === was) return
      was = on
      nav.scrollTop = 0
      cascade(nav.querySelectorAll(on ? 'li' : 'h2, li'), { direction: on ? 1 : -1 })
    })
  })
  // Le repère glisse vers la rubrique ouverte.
  $effect(() => {
    void [at, searching, lang(), groups]
    void tick().then(() => {
      const el = nav?.querySelector<HTMLElement>('[aria-current]')
      if (el) marker(nav, el)
      else nav?.querySelector(':scope > .kn-marker')?.remove()
    })
  })

  // ── « Enregistré » ────────────────────────────────────────────────────────
  let told = $state(false)
  let timer: ReturnType<typeof setTimeout>
  let count = untrack(() => saved)
  $effect(() => {
    if (saved === count) return
    count = saved
    told = true
    clearTimeout(timer)
    timer = setTimeout(() => (told = false), 1500)
  })

  function key(e: KeyboardEvent) {
    if (e.defaultPrevented) return
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'f') {
      e.preventDefault()
      box.select()
      box.focus()
    } else if (e.key === 'Escape') {
      if (query) {
        query = ''
        box.focus({ preventScroll: true })
      } else onback()
    }
  }
  function keyNav(e: KeyboardEvent) {
    const d = { ArrowDown: 1, ArrowUp: -1 }[e.key]
    if (!d) return
    e.preventDefault()
    const all = [...nav.querySelectorAll<HTMLElement>('button')]
    all[(all.indexOf(document.activeElement as HTMLElement) + d + all.length) % all.length]?.focus()
  }
  function keySearch(e: KeyboardEvent) {
    if (e.key === 'ArrowDown') {
      e.preventDefault()
      nav.querySelector<HTMLElement>('button')?.focus()
    } else if (e.key === 'Enter' && found?.[0]) goTo(found[0])
  }
  const goTo = (f: { id: string; rubric: Rubric }) => {
    query = ''
    go(f.rubric.id, f.id)
  }
</script>

<svelte:window onkeydown={key} />

<div class="kn rg settings" class:rg-app={app} data-theme={theme} data-tint={tint}>
  <div class="rg-ui">
    <Caption />
    <aside class="rg-rail">
      <div class="rg-hq">
        <button type="button" class="o-ic" aria-label={T('retour')} title={T('retour')} onclick={onback}><Icon name="retour" /></button>
        <label class="rg-q"><Icon name="loupe" /><span class="kn-sr">{T('cherche')}</span><input type="search" placeholder={T('chercheC')} autocomplete="off" spellcheck="false" bind:this={box} bind:value={query} onkeydown={keySearch} /></label>
      </div>
      <div class="rg-tete">{@render head(go)}</div>
      <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
      <nav aria-label={T('rubriques')} bind:this={nav} onkeydown={keyNav}>
        {#if found}
          <p class="rg-nb" role="status">{!found.length ? T('vide', { q: query.trim() }) : found.length > 1 ? T('trouves', { x: found.length }) : T('trouve1')}</p>
          <ul class="rg-trouve">
            {#each found as f (f.rubric.id + f.id)}<li><button type="button" onclick={() => goTo(f)}><b>{T(`setting.${f.id}.label`)}</b><small>{f.rubric.title}</small></button></li>{/each}
          </ul>
        {:else}
          {#each groups as g, i (i)}
            {#if g.title}<h2><Scope computer={!!g.computer} /><span>{g.title}</span></h2>{/if}
            <ul>
              {#each g.rubrics as r (r.id)}
                <li><button type="button" aria-current={r.id === at ? 'page' : undefined} onclick={() => go(r.id)}><Icon name={r.icon} /><span>{r.title}</span>{#if r.locked}<Icon name="cadenas" class="rg-cad" />{/if}</button></li>
              {/each}
            </ul>
          {/each}
        {/if}
      </nav>
      {@render foot?.()}
    </aside>
    <main class="rg-page" tabindex="-1" bind:this={view}>
      <div class="rg-feuille" bind:this={sheet}>
        <header>
          <h1>{title}</h1>
          {#if scope != null}<span class="rg-pour"><Scope computer={scope} />{tx('settings', scope ? 'tousApp' : 'seulMoi', page.names)}</span>{/if}
          {@render tools?.()}
          <p>{help}</p>
        </header>
        {@render body()}
      </div>
    </main>
    <p class="o-dit" class:la={told} role="status">{#if told}<Icon name="ok" />{T('saved')}{/if}</p>
  </div>
</div>

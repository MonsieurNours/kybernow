<!-- « Statistiques » : la latence, le trajet d'une image sur l'échelle d'une image, deux courbes, puis les lignes. -->
<script lang="ts">
  import { lang, tx } from '../lib/texts.svelte'
  import type { Asks, StatsFacts, Step } from './facts'
  import Graph from './Graph.svelte'
  import Head from './Head.svelte'
  import Row from './Row.svelte'
  import Switch from './Switch.svelte'

  let { facts, game = false, ask, onclose }: { facts: StatsFacts; game?: boolean; ask: Asks; onclose: () => void } = $props()
  const s = (k: string) => tx('session', k)
  const nb = (v: number) => (lang() === 'fr' ? v.toFixed(1).replace('.', ',') : v.toFixed(1))

  const PLACES = [
    { id: 'computer', cls: 'l-ordi' },
    { id: 'network', cls: 'l-reseau' },
    { id: 'here', cls: 'l-ici' },
  ] as const
  const total = $derived(facts.steps.reduce((a, x) => a + (x.ms ?? 0), 0))
  const scale = $derived(Math.max(total * 1.08, facts.frame * 1.12) || 1)
  const placed = $derived.by(() => {
    let x = 0
    return facts.steps.map((e) => {
      const at = x
      x += e.ms ?? 0
      return { ...e, at }
    })
  })
  const of = (place: Step['place']) => placed.filter((e) => e.place === place)
  const sum = (l: { ms: number | null }[]) => (l.every((e) => e.ms === null) ? '–' : nb(l.reduce((a, e) => a + (e.ms ?? 0), 0)))
</script>

{#snippet pin()}<Switch title={s('statistics.keepOnScreen')} flip={{ on: facts.pinned }} onflip={(on) => ask({ do: 'pin', on })} />{/snippet}
{#snippet rows()}<dl class="ks-dl">{#each facts.rows as [k, v] (k)}<div><dt>{k}</dt><dd>{v}</dd></div>{/each}</dl>{/snippet}

<Head title={s('group.statistics')} {onclose} />
{#if game}
  <div class="ks-corps sta1">{#each facts.curves as c (c.name)}<Graph curve={c} />{/each}{@render rows()}{@render pin()}</div>
{:else}
  <div class="ks-corps deux sta">
    <div class="ks-a">
      <p class="ks-gros"><b>{facts.latency === null ? '–' : nb(facts.latency)}</b><span>ms</span><small>{s('statistics.fromCaptureToYourScreen')}</small></p>
      <div class="ks-casc" style:--im="{(facts.frame / scale) * 100}%">
        <span class="ks-une"><em>{s('statistics.n1Frame')}</em></span>
        {#each PLACES as p (p.id)}
          {@const list = of(p.id)}
          <div class="ks-lieu {p.cls}">
            {#if list.length > 1}<p><b>{s(p.id === 'computer' ? 'statistics.onTheComputer' : 'statistics.onThisDevice')}</b><span class="ks-m">{sum(list)}</span></p>{/if}
            {#each list as e (e.name)}
              <div class="ks-et" title={e.help}>
                <span>{e.name}</span><i>{#if e.ms !== null}<u style:left="{(e.at / scale) * 100}%" style:width="{(e.ms / scale) * 100}%"></u>{/if}</i><span class="ks-m">{e.ms === null ? '–' : nb(e.ms)}</span>
              </div>
            {/each}
          </div>
        {/each}
      </div>
      {#if facts.relayed}<Row title={s('common.viaTheRelay')} help={facts.relayed} />{:else if facts.direct}<Switch title={tx('settings', 'setting.directe.label')} flip={facts.direct} onflip={(on) => ask({ do: 'direct', on })} />{/if}
      {@render pin()}
    </div>
    <div class="ks-z">{#each facts.curves as c (c.name)}<Graph curve={c} />{/each}{@render rows()}</div>
  </div>
{/if}

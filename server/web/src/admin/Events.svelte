<!-- Tout ce qui s'est passé, jour par jour : la semaine d'abord, le reste à la demande. -->
<script lang="ts">
  import { Button } from '$cristal'
  import type { ActivityEvent } from '../lib/api'
  import { hhmm } from '../lib/format'
  import { data, watch } from './data.svelte'
  import { kindOf } from './events'
  import { dayTitle } from './look'
  import { a } from './text'
  import Title from './Title.svelte'

  watch(['events'], 10_000)
  let filter = $state(0)
  let older = $state(false)
  const FILTERS: ((e: ActivityEvent) => boolean)[] = [() => true, (e) => ['connection', 'image'].includes(kindOf(e)), (e) => kindOf(e) === 'access', (e) => kindOf(e) === 'loan', (e) => e.kind === 'warn']
  const matching = $derived((data.events ?? []).filter(FILTERS[filter]))
  const WEEK = 7 * 24 * 3600
  const recent = $derived(matching.filter((e) => Date.now() / 1000 - e.at < WEEK))
  const list = $derived(older || !recent.length ? matching : recent)
  const days = $derived.by(() => {
    const out: { title: string; events: ActivityEvent[] }[] = []
    for (const e of list) {
      const title = dayTitle(e.at)
      if (out.at(-1)?.title !== title) out.push({ title, events: [] })
      out.at(-1)!.events.push(e)
    }
    return out
  })
</script>

<div class="w-corps">
  <Title title={a('eventList.allEvents')} text={a('eventList.connectionsAndChangesOverThe')} />
  <div class="w-col">
    <div class="w-puces" role="group" aria-label={a('eventList.allEvents')}>
      {#each FILTERS as _, i (i)}<button type="button" aria-pressed={filter === i} onclick={() => (filter = i)}>{a(`eventList.filters.${i}`)}</button>{/each}
    </div>
    {#each days as d (d.title)}
      <h2>{d.title}</h2>
      <ol class="w-log">
        {#each d.events as e, i (`${e.at}-${i}`)}
          <li class:al={e.kind === 'warn'}><time datetime={new Date(e.at * 1000).toISOString()}>{hhmm(e.at)}</time><span>{e.text}{#if e.detail}<small>{e.detail}</small>{/if}</span></li>
        {/each}
      </ol>
    {:else}
      {#if data.events}<p class="w-note">{a('home.events.empty')}</p>{/if}
    {/each}
    {#if list.length < matching.length}<Button onclick={() => (older = true)}>{a('eventList.showOlderEvents')}</Button>{/if}
  </div>
</div>

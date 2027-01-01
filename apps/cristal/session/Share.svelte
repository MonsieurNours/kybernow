<!-- « Partager » : trois onglets, partager, prêter, enregistrer. Rien n'est partagé avant « Créer un code ». -->
<script lang="ts">
  import Qr from '../lib/Qr.svelte'
  import { untrack } from 'svelte'
  import { tx } from '../lib/texts.svelte'
  import Btn from './Btn.svelte'
  import type { Asks, ShareFacts, ShareTab } from './facts'
  import Fold from './Fold.svelte'
  import Head from './Head.svelte'
  import Ic from './Ic.svelte'
  import { turn } from './received'
  import Row from './Row.svelte'
  import Seg from './Seg.svelte'
  import Switch from './Switch.svelte'

  let { name, facts, ask, onclose }: { name: string; facts: ShareFacts; ask: Asks; onclose: () => void } = $props()
  const s = (k: string, p?: Record<string, string | number>) => tx('session', k, p)

  const TABS: ShareTab[] = ['share', 'lend', 'record']
  let page: HTMLElement | undefined = $state()
  let tab: ShareTab = $state(untrack(() => facts.tab))
  $effect(() => {
    const next = facts.tab
    untrack(() => next !== tab && turn(page, () => (tab = next), TABS.indexOf(next) > TABS.indexOf(tab) ? 1 : -1))
  })
  const asked = $derived(facts.requests)
  /** Une demande qui arrive, ou qui change de place, ne prend pas un appui déjà parti (docs/link-ui.md). */
  let moved = -Infinity
  let order: string | null = null
  $effect.pre(() => {
    const ids = asked.map((q) => q.id).join()
    if (ids && ids !== order) moved = performance.now()
    order = ids
  })
  const answer = (id: string, yes: boolean) => performance.now() - moved >= 500 && ask({ do: 'answer', id, yes })
</script>

{#snippet code(value: string, help: string)}
  <div class="ks-code">
    <div class="ks-qr" role="img" aria-label={s('share.qrCodeForTheShare')}>
      {#if facts.qr}<Qr size={facts.qr.n} path={facts.qr.d} />{/if}
    </div>
    <div>
      <span class="ks-chiffres" aria-label="{s('share.code')} {value}">{value}</span>
      <p>{help}</p>
      <div class="ks-pied">
        {#if tab === 'share'}
          <Btn label={s(facts.copied === 'ok' ? 'share.linkCopied' : 'share.copyLink')} disabled={facts.waiting} onclick={() => ask({ do: 'copy' })} />
          <Btn class="nu" label={s('share.newCode')} disabled={facts.busy} onclick={() => ask({ do: 'code' })} />
        {:else}
          <Btn label={s(facts.copied === 'ok' ? 'share.linkCopied' : 'share.copyLink')} disabled={facts.waiting} onclick={() => ask({ do: 'copy' })} />
          <Btn class="nu" label={s('lend.cancelCode')} disabled={facts.busy} onclick={() => ask({ do: 'cancel-lend' })} />
        {/if}
      </div>
    </div>
  </div>
  {#if facts.note}<p class="ks-note">{facts.note}</p>{/if}
  {#if facts.copied === 'fail' && facts.link}<input class="ks-lienc" readonly value={facts.link} aria-label={s('share.copyLink')} onfocus={(e) => e.currentTarget.select()} />{/if}
{/snippet}

{#snippet requests()}
  {#each asked as q (q.id)}
    <Fold open>
      <div class="ks-dem">
        <div><b>{q.title}</b><small>{q.locked ?? q.detail}</small></div>
        <Btn label={s('common.decline')} disabled={facts.busy} onclick={() => answer(q.id, false)} />
        <Btn class="pr" label={s('common.accept')} disabled={facts.busy || !!q.locked} onclick={() => answer(q.id, true)} />
      </div>
    </Fold>
  {/each}
{/snippet}

<Head title={tab === 'share' ? s('share.share', { n: name }) : tab === 'lend' ? s('lend.lend', { n: name }) : s('recording.recordTheSession')} {onclose} />
<div class="ks-corps">
  <Seg class="ks-seg ks-ong" label={s('group.share')} options={TABS.map((value) => ({ value, label: s(`sharePages.${value}`) }))} value={facts.tab} onpick={(value) => ask({ do: 'tab', value: value as ShareTab })} />
  <div class="ks-pg" bind:this={page}>
    {#if facts.refused}
      <p class="ks-intro">{facts.refused}</p>
    {:else if tab === 'share'}
      {#if !facts.code}
        <p class="ks-intro">{s('share.someoneWatchesOrPlaysWith')}</p>
        {@render requests()}
        <div class="ks-pied"><Btn class="pr" label={s('share.createACode')} disabled={facts.busy} onclick={() => ask({ do: 'code' })} /></div>
      {:else}
        {@render code(facts.code, s('share.joinWithACodeIn'))}
        {@render requests()}
        {#if facts.full}<p class="ks-note">{facts.full}</p>{/if}
        <div class="ks-invs">
          <h3>{s('share.guests')}</h3>
          {#each facts.guests as g (g.id)}
            <div class="ks-inv">
              <div><b>{g.name}</b> · {g.role}<small>{g.detail}</small></div>
              <div class="ks-pied">
                <button type="button" class="ks-pil" aria-pressed={g.pads} onclick={() => ask({ do: 'right', id: g.id, right: 'pads' })}><Ic name={g.pads ? 'ok' : 'pad'} />{s('share.controllers')}</button>
                <button type="button" class="ks-pil" aria-pressed={g.keyboard} onclick={() => ask({ do: 'right', id: g.id, right: 'keyboard' })}><Ic name={g.keyboard ? 'ok' : 'clavier'} />{s('share.keyboardAndMouse')}</button>
                <button type="button" class="ks-pil nu" onclick={() => ask({ do: 'remove', id: g.id })}>{s('share.remove')}</button>
              </div>
            </div>
          {:else}<p>{s('share.nobodyYet')}</p>{/each}
        </div>
        {#if facts.speak !== undefined}<Switch title={s('share.letGuestsSpeak')} flip={{ on: facts.speak }} onflip={(on) => ask({ do: 'speak', on })} />{/if}
        <div class="ks-pied"><Btn label={s('share.stopSharing')} disabled={facts.busy} onclick={() => ask({ do: 'stop-sharing' })} /></div>
      {/if}
    {:else if tab === 'lend'}
      {@render requests()}
      {#if facts.code}
        {@render code(facts.code, s('lend.forOneSessionValidFor'))}
        <p class="ks-intro">{s('lend.yourFriendPlaysAloneOn')}</p>
      {:else}
        <p class="ks-intro">{s('lend.yourFriendPlaysAloneOn')}</p>
        <Row title={s('lend.duration')} class="haut2 deuxl">
          <Seg label={s('lend.duration')} options={['n1Hour', 'n2Hours', 'n4Hours', 'untilITakeItBack'].map((k, value) => ({ value, label: s(`lend.${k}`) }))} value={facts.duration} onpick={(value) => ask({ do: 'duration', value })} />
        </Row>
        <Row title={s('lend.steamAccount')} class="haut2">
          <Seg label={s('lend.steamAccount')} options={['theirSteamAccount', 'yourSteamAccount'].map((k, value) => ({ value, label: s(`lend.${k}`) }))} value={facts.steam} onpick={(value) => ask({ do: 'steam', value })} />
        </Row>
        <p class="ks-note">{s('lend.theySeeNeitherYourDesktop')}</p>
        <div class="ks-pied"><Btn class="pr" label={s('share.createACode')} disabled={facts.busy} onclick={() => ask({ do: 'lend-code' })} /></div>
      {/if}
    {:else}
      <p class="ks-intro">{s('recording.thePictureAndSoundGo')}</p>
      {#if facts.recording !== undefined}<p class="ks-tps"><Ic name="rond" /><span class="ks-m">{facts.recording}</span></p>{/if}
      <div class="ks-pied">
        <Btn class="pr" icon={facts.recording === undefined ? 'rond' : undefined} label={s(facts.recording === undefined ? 'sharePages.record' : 'recording.stopRecording')} disabled={facts.busy} onclick={() => ask({ do: 'record' })} />
      </div>
    {/if}
    {#if facts.error}<p class="ks-note av" role="alert">{facts.error}</p>{/if}
  </div>
</div>

<!-- « Prêter {ordinateur} » : la durée, le compte Steam, puis le code à donner et son lien. -->
<script lang="ts">
  import { untrack } from 'svelte'
  import { Button, Choice, CodeTiles, Icon, Qr, Surface } from '$cristal'
  import { tx } from '$cristal/texts'
  import type { LendCode } from '../lib/api'
  import { t } from '../lib/i18n/index.svelte'

  let { open, name, code, apps, duration, steam, working = false, error = '', from, onclose, oncreate, oncancel, oncopy }: {
    open: boolean
    name: string
    code: LendCode | null
    /** Ce que l'ami pourra ouvrir. */
    apps: { name: string; kind: string }[]
    /** Les choix proposés : ceux des réglages. */
    duration: number | null
    steam: 'friend' | 'host'
    working?: boolean
    error?: string
    from?: () => HTMLElement | null | undefined
    onclose: () => void
    oncreate: (duration: number | null, steam: 'friend' | 'host') => void
    oncancel: () => void
    oncopy: () => Promise<boolean>
  } = $props()
  const L = (k: string, v = {}) => tx('settings', `lend.${k}`, v)
  const DURATIONS = [3600, 7200, 14400, null]
  let hours = $state(untrack(() => Math.max(0, DURATIONS.indexOf(duration))))
  let whose = $state(untrack(() => (steam === 'host' ? 1 : 0)))
  // À chaque ouverture, les choix du moment : ils ont pu changer dans la page derrière.
  $effect.pre(() => {
    if (!open) return
    untrack(() => {
      hours = Math.max(0, DURATIONS.indexOf(duration))
      whose = steam === 'host' ? 1 : 0
    })
  })
  let copied = $state(false)
  $effect(() => {
    if (!code) copied = false
  })
  const games = $derived(apps.filter((a) => a.kind !== 'steam').length)
  const count = (n: number) => (n < 10 ? L(`nombres.${n}`) : String(n))
  const cap = (x: string) => x.charAt(0).toUpperCase() + x.slice(1)
  const allowed = $derived(cap(games > 1 && games === apps.length - 1 ? L('steamAndGames', { n: count(games) }) : L('apps', { n: count(apps.length) })))
</script>

{#snippet permitted()}
  <div class="allowed">
    <span><b>{L('allowedApps')}</b><small>{allowed}</small></span>
    <span class="arts" aria-hidden="true">{#each apps.slice(0, 6) as a (a.kind + a.name)}<i><Icon name="apps" /></i>{/each}</span>
  </div>
{/snippet}

<Surface {open} {onclose} {from} place="dialog" class="lend-code" labelledby="lend-code-t">
  <h2 id="lend-code-t">{L('lend', { n: name })}</h2>
  {#if code}
    <div class="code">
      <div>
        <CodeTiles code={code.code} />
        <p class="soft">{L('forOneSessionValidFor')}</p>
        <div class="acts"><Button size="small" icon={copied ? 'ok' : undefined} onclick={() => void oncopy().then((ok) => (copied = ok))}>{L(copied ? 'linkCopied' : 'copyLink')}</Button><Button size="small" kind="bare" disabled={working} onclick={oncancel}>{L('cancelTheCode')}</Button></div>
      </div>
      {#if code.qr}<div class="qr"><Qr size={code.qr.size} path={code.qr.path} /></div>{/if}
    </div>
    {@render permitted()}
    <p class="soft after">{L('yourFriendEntersThisCode')}</p>
  {:else}
    <div class="line"><span>{L('duration')}</span><Choice label={L('duration')} options={[0, 1, 2, 3].map((value) => ({ value, label: L(`dureeV.${value}`) }))} value={hours} onpick={(v) => (hours = v)} /></div>
    <div class="line"><span>{L('steamAccount')}</span><Choice label={L('steamAccount')} options={[0, 1].map((value) => ({ value, label: L(`steamV.${value}`) }))} value={whose} onpick={(v) => (whose = v)} /></div>
    <p class="soft">{L(`steamT.${whose}`, { a: t('lend.your_friend') })}</p>
    {@render permitted()}
    <p class="care">{L('aGameCanReadYour')}</p>
    <div class="acts big"><Button kind="primary" size="large" disabled={working} onclick={() => oncreate(DURATIONS[hours], whose ? 'host' : 'friend')}>{L('createACode')}</Button><Button kind="bare" size="large" onclick={onclose}>{L('cancel')}</Button></div>
  {/if}
  {#if error}<p class="kn-error" role="alert">{error}</p>{/if}
</Surface>

<style>
  :global(.at-dialog > .surface.lend-code) {
    width: min(560px, 100% - 40px);
    padding: 32px 34px 28px;
  }
  h2 {
    font-size: 29px;
    letter-spacing: -0.024em;
  }
  .soft {
    color: var(--kn-muted);
  }
  .line + .soft {
    margin-top: 10px;
    color: var(--kn-text-second);
  }
  .after {
    margin-top: 14px;
    color: var(--kn-text-second);
  }
  .line {
    display: grid;
    grid-template-columns: 150px 1fr;
    align-items: center;
    gap: 12px;
    margin-top: 18px;
  }
  .line > span {
    font-weight: 600;
  }
  .code {
    display: flex;
    justify-content: space-between;
    gap: 24px;
    margin-top: 20px;
  }
  .code :global(.code) {
    font-size: 33px;
    margin-bottom: 12px;
  }
  .qr {
    flex: none;
    width: 152px;
    height: 152px;
    border-radius: 10px;
    overflow: hidden;
  }
  .acts {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
    margin-top: 22px;
  }
  .allowed {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 18px;
    margin-top: 18px;
    padding-top: 16px;
    border-top: 1px solid var(--kn-line);
  }
  .allowed :is(b, small) {
    display: block;
    line-height: 1.35;
  }
  .allowed small {
    font-size: 15px;
    color: var(--kn-muted);
  }
  .arts {
    display: flex;
    gap: 6px;
  }
  .arts i {
    display: grid;
    place-items: center;
    width: 32px;
    height: 44px;
    border-radius: 5px;
    font-size: 15px;
    color: #c9bfff;
    background: linear-gradient(135deg, #2c3a48, #101820 55%, #2a2368);
  }
  .care {
    margin-top: 14px;
    padding-top: 14px;
    border-top: 1px solid var(--kn-line);
    font-size: 15px;
    color: var(--kn-muted);
  }
</style>

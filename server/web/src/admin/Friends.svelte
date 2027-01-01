<!-- Le prêt (docs/pret.md) : les amis, leurs créneaux, les derniers prêts, et la fiche d'un ami à droite. -->
<script lang="ts">
  import { Button, Icon, Rich } from '$cristal'
  import { api, type LendFriend, type LendSettings } from '../lib/api'
  import { copyText } from '../lib/format'
  import { isLent, lentLine } from '../lib/lend'
  import { t } from '../lib/i18n/index.svelte'
  import { app, errorText, notify, refreshStatus } from '../lib/store.svelte'
  import Band from './Band.svelte'
  import { data, read, watch } from './data.svelte'
  import FriendForm from './FriendForm.svelte'
  import { friendLine, loanLine } from './look'
  import { go, href } from './nav.svelte'
  import Prints from './Prints.svelte'
  import Qr from './Qr.svelte'
  import { a } from './text'
  import Title from './Title.svelte'

  /** `''`, `nouveau`, ou l'identifiant d'un ami, suivi de `/lien`. */
  let { step }: { step: string } = $props()

  watch(['friends', 'loans'], 10_000)
  watch(['pairing'], 60_000)
  let settings = $state<LendSettings | null>(null)
  let busy = $state(false)
  api.lendSettings().then((s) => (settings = s), () => {})

  const id = $derived(step.split('/')[0])
  const friend = $derived<LendFriend | null>((data.friends ?? []).find((f) => f.id === id) ?? null)
  const adding = $derived(step === 'nouveau')
  const linking = $derived(!!friend && step.endsWith('/lien'))
  const view = $derived(app.status?.lend ?? null)

  let invite = $state<{ id: string; link: string; web: string } | null>(null)
  $effect(() => {
    if (!linking || !friend || invite?.id === friend.id) return
    const who = friend.id
    api.lendInvite(who).then((v) => (invite = { id: who, ...v }), (e) => notify('error', errorText(e)))
  })
  let copied = $state(false)
  async function copy() {
    if (!invite || !(await copyText(invite.web))) return notify('error', t('devices.copyFailed'))
    copied = true
    setTimeout(() => (copied = false), 2400)
  }
  async function enable() {
    busy = true
    try {
      settings = await api.setLendSettings({ enabled: true })
      refreshStatus()
    } catch (e) {
      notify('error', errorText(e))
    } finally {
      busy = false
    }
  }
</script>

<div class="w-corps">
  {#if view && isLent(view)}<Band dot="on" text={lentLine(view)} action={a('common.edit')} href={href('acces/pret/maintenant')} />
  {:else if view?.requests.length}<Band text={t(view.requests[0].slot ? 'lend.requests.slot' : 'lend.requests.asks', { name: view.requests[0].name })} action={a('banner.viewTheRequest')} href={href('acces/pret/maintenant')} />
  {:else if view?.code}<Band text={t('lend.admin.state.code.title')} action={t('cristal.lend.seeCode')} href={href('acces/pret/maintenant')} />{/if}

  <Title title={a('friends.lending')} text={a('friends.yourFriendsBorrowTheComputer')}>
    {#if !step && settings?.enabled !== false}<Button kind="primary" icon="plus" href={href('acces/pret/nouveau')}>{a('friends.addAFriend')}</Button>{/if}
  </Title>
  <div class="w-col">
    {#if settings && !settings.enabled}
      <h2>{t('lend.admin.off.title')}</h2>
      <ul class="w-liste">
        <li><Icon name="code" /><div><b>{t('lend.admin.off.code')}</b><small>{t('lend.admin.off.codeText')}</small></div></li>
        <li><Icon name="accounts" /><div><b>{t('lend.admin.off.friends')}</b><small>{t('lend.admin.off.friendsText')}</small></div></li>
        <li><Icon name="horloge" /><div><b>{t('lend.admin.off.slots')}</b><small>{t('lend.admin.off.slotsText')}</small></div></li>
      </ul>
      <p class="w-note">{t('lend.admin.off.warning')}</p>
      <Button kind="primary" disabled={busy} onclick={enable}>{t('lend.admin.off.enable')}</Button>
    {:else}
      <h2>{a('friends.friends')}</h2>
      {#if data.friends?.length}
        <ul class="w-liste">
          {#each data.friends as f (f.id)}
            <li class:la={f.id === id}>
              <i class="w-ini" aria-hidden="true">{f.name[0]?.toUpperCase()}</i>
              <div><b>{f.name}</b><small>{friendLine(f, data.loans)}</small></div>
              <Button size="small" href={href(`acces/pret/${f.id}`)}>{a('common.edit')}<span class="kn-sr"> {f.name}</span></Button>
            </li>
          {/each}
        </ul>
      {:else if data.friends}<p class="w-note">{t('lend.friends.sub')}</p>{/if}
      <h2>{a('friends.recentLoans')}</h2>
      {#if data.loans?.length}
        <table class="w-tab"><tbody>{#each data.loans as p, i (`${p.since}-${i}`)}<tr><td>{loanLine(p)}</td><td>{t(`lend.admin.history.end.${p.reason}`, { name: p.name })}</td></tr>{/each}</tbody></table>
      {:else if data.loans}<p class="w-aide">{t('lend.admin.history.empty')}</p>{/if}
    {/if}
  </div>
  {#if linking && friend}
    <section class="w-cote kn-slab" aria-labelledby="t-lien">
      <h2 id="t-lien">{a('friends.sLink', { personne: friend.name })}</h2>
      {#if invite}
        <Qr text={invite.link} label={t('lend.friends.inviteQr', { name: friend.name })} />
        <p><Rich text={a('friends.scansThisQrCodeWith', { personne: friend.name, identifiant: friend.login })} /></p>
        <p class="kn-code-text w-adr">{invite.web.replace(/^https?:\/\//, '')}</p>
        <Prints who={friend.name} />
      {/if}
      <div class="act"><Button kind="primary" icon="lien" disabled={!invite} onclick={copy}>{a(copied ? 'common.linkCopied' : 'common.copyTheLink')}</Button><Button kind="bare" href={href(`acces/pret/${friend.id}`)}>{a('common.back')}</Button></div>
    </section>
  {:else if adding || friend}
    {#key adding ? 'nouveau' : friend!.id}
      <FriendForm {friend} onsaved={async (f) => (await read('friends'), go(f && !friend ? `acces/pret/${f.id}/lien` : 'acces/pret'))} />
    {/key}
  {/if}
</div>

<!-- Ajouter un appareil : chez vous, on compare un code ; ailleurs, on prépare une invitation (docs/invitations.md). -->
<script lang="ts">
  import { onMount } from 'svelte'
  import { Button, Choice, CodeTiles, Dot, Icon } from '$cristal'
  import { BlockThumb } from '$cristal/thumb'
  import crystal from '../../../../brand/v3/produits/plongee/images/m-deux-spectre.webp?url'
  import { api, type InviteShown, type PairRequest } from '../lib/api'
  import { copyText, dayOf } from '../lib/format'
  import { list, t, tn } from '../lib/i18n/index.svelte'
  import { poll } from '../lib/poll'
  import { app, errorText, notify } from '../lib/store.svelte'
  import { data, put, read, watch } from './data.svelte'
  import FormField from './FormField.svelte'
  import { session } from './live.svelte'
  import { go, href } from './nav.svelte'
  import OldApps from './OldApps.svelte'
  import { accept, refuse, requestLine, steady, waiting } from './pairing.svelte'
  import Prints from './Prints.svelte'
  import Qr from './Qr.svelte'
  import { a } from './text'
  import Title from './Title.svelte'

  /** `''`, `code`, `role`, `lien`, `invite`. */
  let { step }: { step: string } = $props()

  const computer = $derived(app.status?.hostname ?? t('app.host.thisComputer'))
  const requests = $derived(waiting(app.status?.pair_requests))
  /** L'appareil dont on a comparé le code : celui-là, même si un autre demande entre-temps. Ne vaut que pour l'étape qui suit. */
  let compared = $state<PairRequest | null>(null)
  let role = $state<'added' | 'trusted'>('added')
  let busy = $state(false)

  // Sans code comparé (adresse ouverte directement, retour en avant), rien à décider : on revient au code.
  $effect(() => {
    if (step !== 'role') compared = null
    else if (!compared) go('acces/ajouter/code')
  })

  function match(r: PairRequest) {
    if (!steady()) return
    compared = r
    role = 'added'
    go('acces/ajouter/role')
  }
  async function notMine(r: PairRequest) {
    if (!steady()) return
    busy = true
    await refuse(r)
    busy = false
  }
  async function add(e: SubmitEvent) {
    e.preventDefault()
    if (!compared) return
    busy = true
    const ok = await accept(compared, role === 'trusted')
    busy = false
    go(ok ? 'acces' : 'acces/ajouter/code')
  }

  // Le lien ou le QR code, quand l'appareil ne voit pas l'ordinateur.
  watch(['pairing'], 60_000)
  const fingerprint = $derived((data.pairing?.fingerprint ?? '').replace(/^sha256:/, '').replaceAll(':', '').toUpperCase().match(/../g)?.slice(0, 8).join(':') ?? '')
  let copied = $state(false)
  let timer: ReturnType<typeof setTimeout> | undefined
  onMount(() => () => clearTimeout(timer))
  async function copy(text: string) {
    if (!(await copyText(text))) return notify('error', t('devices.copyFailed'))
    copied = true
    clearTimeout(timer)
    timer = setTimeout(() => (copied = false), 2400)
  }

  // L'invitation.
  let name = $state('')
  let days = $state(7)
  let nameError = $state('')
  let shown = $state<InviteShown | null>(null)
  const invite = $derived(shown?.invite ?? null)
  const full = $derived(!!data.invites && data.invites.invites.length >= data.invites.max)
  if (typeof window !== 'undefined') read('invites')
  async function create(e: SubmitEvent) {
    e.preventDefault()
    nameError = name.trim() ? '' : t('cristal.invite.name')
    if (nameError) return
    busy = true
    try {
      shown = await api.createInvite(name.trim(), days)
      put('invites', shown)
    } catch (err) {
      notify('error', errorText(err))
    } finally {
      busy = false
    }
  }
  /** Le relais prend le code : le lien qui le porte arrive un instant après. */
  const joining = $derived(invite?.relay?.state === 'connecting')
  $effect(() => {
    const id = invite?.id
    if (!joining || !id) return
    return poll(async () => {
      const view = await api.invites()
      put('invites', view)
      const fresh = view.invites.find((i) => i.id === id)
      if (fresh && shown) shown = { ...shown, ...view, invite: fresh }
    }, 1500)
  })

  const ROWS = [
    { label: 'addDevice.openTheComputer', can: [true, true, true] },
    { label: 'addDevice.changeTheComputersSettings', can: [false, false, true] },
    { label: 'addDevice.restartItUpdateIt', can: [false, false, true] },
  ]
  const ROLES = ['addDevice.byInvitation', 'addDevice.addedDevice', 'addDevice.trustedDevice']
</script>

<div class="w-corps">
  {#if step === 'code'}
    <Title title={a('addDevice.addItHere')} />
    <div class="w-deux">
      <ol class="w-pas">
        <li><i>1</i><span><b>{a('addDevice.openKybernowLinkOnThe')}</b></span></li>
        <li><i>2</i><span><b>{a('addDevice.choose', { ordinateur: computer })}</b></span></li>
        <li><i>3</i><span><b>{a('addDevice.compareTheCode')}</b><small>{a('addDevice.theSameCodeMustAppear')}</small>{#if requests.length}<small class="same">{a('request.help')}</small>{/if}</span></li>
      </ol>
      <div class="w-dems">
        <p class="kn-sr" role="status">{list(requests.map((r) => a('addDevice.isAskingForAccess', { appareil: r.name })))}</p>
        {#if requests.length > 1}<p class="a-nb"><Dot state="waiting" />{tn('cristal.requests', requests.length)}</p>{/if}
        {#each requests as r (r.id)}
          <section class="kn-slab w-secu" aria-labelledby="t-{r.id}">
            <h2 id="t-{r.id}">{a('addDevice.isAskingForAccess', { appareil: r.name })}</h2>
            <p class="kn-second a-de">{requestLine(r, session.now)}</p>
            <CodeTiles code="{r.code.slice(0, 3)} {r.code.slice(3)}" />
            <div class="act"><Button kind="primary" disabled={busy} onclick={() => match(r)}>{a('addDevice.theCodesMatch')}</Button><Button disabled={busy} onclick={() => notMine(r)}>{a('addDevice.thisIsntMyDevice')}</Button></div>
          </section>
        {:else}
          <section class="kn-slab w-secu">
            <h2>{t('cristal.add.waiting')}</h2>
            <p class="kn-second">{t('cristal.add.waitingText')}</p>
          </section>
        {/each}
        <OldApps />
      </div>
    </div>
    <p class="w-autre"><b>{a('addDevice.doesntItShowUp')}</b><Button kind="bare" size="small" icon="code" href={href('acces/ajouter/lien')}>{a('addDevice.useAQrCodeOr')}</Button></p>
  {:else if step === 'role' && compared}
    <Title title={a('addDevice.whatCanDo', { appareil: compared.name })} />
    <form class="w-col" onsubmit={add}>
      <div class="w-cartes" role="radiogroup" aria-label={a('addDevice.whatCanDo', { appareil: compared.name })}>
        <label class="w-carte"><input type="radio" name="role" value="added" bind:group={role} /><Icon name="tablet" /><span><b>{a('addDevice.openTheComputer')}</b><small>{a('addDevice.playWorkChooseItsPicture')}</small></span></label>
        <label class="w-carte"><input type="radio" name="role" value="trusted" bind:group={role} /><Icon name="lend" /><span><b>{a('addDevice.makeItATrustedDevice')}</b><small>{a('addDevice.itCanAlsoChangeThe')}</small></span></label>
      </div>
      <div class="act"><Button type="submit" kind="primary" disabled={busy}>{a('addDevice.addTheDevice')}</Button><Button kind="bare" href={href('acces/ajouter')}>{a('common.cancel')}</Button></div>
      <p class="w-aide">{a('addDevice.youCanChangeYourMind')}</p>
    </form>
  {:else if step === 'lien'}
    <Title title={a('addDevice.theDeviceCantSeeThe')} />
    <div class="w-qr">
      {#if data.pairing}<Qr text={data.pairing.link} label={t('devices.add.qrLabel')} />{:else}<i class="qr"></i>{/if}
      <div>
        <p>{a('addDevice.itIsOnAnotherWi')}</p>
        <div class="act"><Button icon="lien" disabled={!data.pairing} onclick={() => copy(data.pairing!.link)}>{a(copied ? 'common.linkCopied' : 'common.copyTheLink')}</Button><Button kind="bare" href={href('acces/ajouter/code')}>{a('common.back')}</Button></div>
      </div>
    </div>
    <div class="w-col">
      <details class="w-det">
        <summary><b>{a('addDevice.whatTheLinkContains')}</b><Icon name="bas" /></summary>
        <div><p>{a('addDevice.theAddressOfThisComputer')}</p><p class="kn-code-text">{fingerprint}</p></div>
      </details>
    </div>
  {:else if step === 'invite' && invite && shown}
    <Title title={a('addDevice.theInvitationIsReady')} text={a('addDevice.sendTheCodeAndThe')} />
    <div class="w-col">
      <dl class="w-secrets">
        <div><dt>{a('addDevice.code')}</dt><dd><CodeTiles code="{invite.code.slice(0, 3)} {invite.code.slice(3)}" /></dd></div>
        <div><dt>{a('addDevice.password')}</dt><dd class="kn-code-text">{shown.password}</dd></div>
      </dl>
      <p class="w-note">{a('addDevice.writeItDownNowIt')}</p>
      <Prints />
      <p class="w-aide">{a('addDevice.validUntilForFiveDevices', { date: dayOf(invite.expires) })}</p>
      {#if joining}<p class="w-aide" role="status">{t('share.relayPreparing')}</p>{:else if !shown.relay.set}<p class="w-aide">{t('devices.invites.noRelay')}</p>{/if}
      <div class="act"><Button kind="primary" href={href('acces')}>{a('common.done')}</Button><Button icon="lien" disabled={joining} onclick={() => copy(invite.link)}>{a(copied ? 'common.linkCopied' : 'common.copyTheLink')}</Button></div>
    </div>
  {:else if step === 'invite'}
    <Title title={a('addDevice.inviteADevice')} text={a('addDevice.thePersonWillEnterThe')} />
    <form class="w-col" onsubmit={create} novalidate>
      <FormField label={a('addDevice.nameSoYouCanTell')} bind:value={name} maxlength={40} error={nameError} />
      <fieldset>
        <legend id="l-fin">{a('addDevice.endOfAccess')}</legend>
        <Choice labelledby="l-fin" options={[1, 7, 30].map((d, i) => ({ value: d, label: a(`addDevice.endDates.${i}`) }))} value={days} onpick={(d) => (days = d)} />
      </fieldset>
      <p class="w-note">{a('addDevice.anInvitationNeverAllowsAnyone')}</p>
      {#if full}<p class="w-aide">{t('devices.invites.max')}</p>{/if}
      <div class="act"><Button type="submit" kind="primary" disabled={busy || full}>{a('addDevice.createTheInvitation')}</Button><Button kind="bare" href={href('acces/ajouter')}>{a('common.cancel')}</Button></div>
    </form>
  {:else}
    <Title title={a('addDevice.addADevice')} text={a('addDevice.itDependsOnWhereIt')} />
    <div class="w-duo">
      <section>
        <div class="w-ill" aria-hidden="true"><svg viewBox="0 0 420 130"><path class="z" d="M4 22L60 4H416V126H4z" /><path class="c" d="M116 66H300" /></svg><BlockThumb /><Icon name="tablet" /></div>
        <h2>{a('addDevice.itIsAtHome')}</h2>
        <p>{a('addDevice.theDeviceIsOnThe')}</p>
        <Button kind="primary" href={href('acces/ajouter/code')}>{a('addDevice.addItHere')}</Button>
      </section>
      <section>
        <div class="w-ill loin" aria-hidden="true"><svg viewBox="0 0 420 130"><path class="z" d="M4 22L40 4H150V126H4z" /><path class="c" d="M116 66L150 66L182 34H262L294 66H300" /></svg><BlockThumb /><img src={crystal} alt="" /><Icon name="tablet" /></div>
        <h2>{a('addDevice.itIsSomewhereElse')}</h2>
        <p>{a('addDevice.youPrepareAnInvitationA')}</p>
        <Button href={href('acces/ajouter/invite')}>{a('addDevice.prepareAnInvitation')}</Button>
      </section>
    </div>
    <section class="w-roles">
      <h2>{a('addDevice.whatEachOneCanDo')}</h2>
      <table class="w-tab roles">
        <thead><tr><td></td>{#each ROLES as r (r)}<th scope="col">{a(r)}</th>{/each}</tr></thead>
        <tbody>
          {#each ROWS as row (row.label)}
            <tr><th scope="row">{a(row.label)}</th>{#each row.can as can, i (i)}<td data-r={a(ROLES[i])}>{#if can}<Icon name="ok" class="oui" />{:else}<i class="w-non"></i>{/if}<span class="kn-sr">{a(can ? 'addDevice.yes' : 'addDevice.no')}</span></td>{/each}</tr>
          {/each}
          <tr><th scope="row">{a('addDevice.endOfAccess')}</th>{#each ROLES as r, i (r)}<td data-r={a(r)}>{a(i ? 'addDevice.whenYouRemoveIt' : 'addDevice.onTheDateChosen')}</td>{/each}</tr>
        </tbody>
      </table>
    </section>
    <p class="w-autre"><b>{a('addDevice.isItForSomebodyElse')}</b><Button kind="bare" size="small" icon="lend" href={href('acces/pret')}>{a('addDevice.lendTheComputerToA')}</Button><Button kind="bare" size="small" icon="teams" href={href('acces/compte')}>{a('addDevice.shareItWithAKybernow')}</Button></p>
  {/if}
</div>

<style>
  /* Au téléphone, la phrase prend sa place sur l'air qui précède la carte : rien ne descend. */
  @media (max-width: 620px) {
    .w-deux:has(.same) {
      gap: 14px;
    }
    li:has(.same) {
      padding-bottom: 0;
    }
    .same {
      min-height: 2lh;
    }
  }
</style>

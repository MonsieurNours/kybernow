<!-- Les réglages qu'on ne touche que pour résoudre un problème : l'encodeur, la capture, le débit, le port, le fichier. -->
<script lang="ts">
  import { onMount, tick } from 'svelte'
  import { Button, Dot, Toggle } from '$cristal'
  import { api, type MicroStatus } from '../lib/api'
  import { t } from '../lib/i18n/index.svelte'
  import { app, errorText, field, kyber, loadKyber, markRestartPending, notify, setValues, value } from '../lib/store.svelte'
  import Confirm from './Confirm.svelte'
  import { drafts } from './drafts.svelte'
  import Pick from './Pick.svelte'
  import Row from './Row.svelte'
  import { busy as stationBusy, follow, start, station } from './station.svelte'
  import { a } from './text'
  import Title from './Title.svelte'

  follow()
  let micro = $state<MicroStatus | null>(null)
  let busy = $state(false)
  onMount(() => {
    loadKyber()
    api.micro().then((m) => (micro = m)).catch(() => {})
  })
  const cable = $derived(!!micro && ((micro.state === 'ready' && micro.device.includes('CABLE')) || (micro.state === 'missing' && (micro.installable || micro.reason.includes('VB-CABLE')))))
  async function installMicro() {
    busy = true
    try {
      micro = await api.microInstall()
      notify(micro.state === 'ready' ? 'ok' : 'error', t(micro.state === 'ready' ? 'imageSound.micro.installed' : 'imageSound.micro.installFailed'))
    } catch (e) {
      notify('error', errorText(e))
    } finally {
      busy = false
    }
  }

  const options = (id: string) => {
    const k = field(id)?.kind
    return k?.type === 'enum' ? k.options.map((o) => ({ value: o.value, label: o.label })) : []
  }
  const changed = (id: string) => kyber.values[id]?.explicit && kyber.values[id]?.value !== field(id)?.default
  const restore = (id: string) => setValues({ [id]: field(id)?.default })

  // PyroWave : proposé, sauf si la carte ne le permet pas.
  const pyro = $derived(field('video.pyrowave'))
  let pyroNo = $state<'' | 'card' | 'tool'>('')
  onMount(() => {
    api.streamInfo().then((i) => (pyroNo = i.pyrowave?.reason === 'vulkan' ? 'card' : i.pyrowave?.reason === 'tool' ? 'tool' : '')).catch(() => {})
  })

  let input: HTMLInputElement | null = $state(null)
  const rate = $derived(Math.round(Number(value('video.minimum_bitrate') ?? 0) / 1_000_000))
  async function edit(what: 'rate' | 'port') {
    drafts.editing = drafts.editing === what ? '' : what
    drafts.number = String(what === 'rate' ? rate : value('network.port'))
    await tick()
    input?.select()
  }
  const ok = $derived(drafts.editing === 'rate' ? Number(drafts.number) >= 1 && Number(drafts.number) <= 1000 : Number.isInteger(Number(drafts.number)) && Number(drafts.number) >= 1024 && Number(drafts.number) <= 65535)
  async function save(e: SubmitEvent) {
    e.preventDefault()
    if (!ok) return
    // Refusé : le champ reste ouvert, avec ce qu'on a tapé.
    const saved = await setValues(drafts.editing === 'rate' ? { 'video.minimum_bitrate': Math.round(Number(drafts.number) * 1_000_000) } : { 'network.port': Number(drafts.number) })
    if (saved) drafts.editing = ''
  }

  // Ouvert et laissé tel quel : relu à la prochaine ouverture.
  if (drafts.raw === drafts.original) drafts.raw = null
  let rawError = $state('')
  /** Le fichier d'aujourd'hui, s'il a changé depuis qu'on l'a ouvert : un réglage enregistré, une autre page. */
  let newer = $state<string | null>(null)
  async function toggleFile() {
    newer = null
    if (drafts.raw !== null) return void (drafts.raw = null)
    try {
      drafts.original = drafts.raw = (await api.rawConfig()).text
      rawError = ''
    } catch (e) {
      notify('error', errorText(e))
    }
  }
  async function saveFile(over = false) {
    if (drafts.raw === null) return
    busy = true
    try {
      const now = (await api.rawConfig()).text
      if (now !== drafts.original && !(over && now === newer)) return void (newer = now)
      newer = null
      await api.updateRawConfig(drafts.raw)
      drafts.original = drafts.raw
      rawError = ''
      markRestartPending()
      kyber.loaded = false
      await loadKyber()
      notify('ok', t('system.advanced.saved'))
    } catch (e) {
      rawError = errorText(e)
    } finally {
      busy = false
    }
  }
</script>

{#snippet back(id: string)}{#if changed(id)}<p class="w-chg"><Dot state="waiting" />{a('advanced.changed')} <Button size="small" kind="bare" onclick={() => restore(id)}>{a('advanced.restoreTheDefaultValue')}</Button></p>{/if}{/snippet}
{#snippet number(what: 'rate' | 'port', label: string)}
  {#if drafts.editing === what}
    <form class="w-change" onsubmit={save}>
      <label class="field"><span class="kn-sr">{label}</span><input bind:this={input} bind:value={drafts.number} inputmode="numeric" autocomplete="off" aria-invalid={!ok || undefined} /></label>
      {#if what === 'port'}<small>{t('system.advanced.confirmPort')}</small>{/if}
      <div class="act"><Button type="submit" size="small" disabled={!ok}>{a('common.save')}</Button><Button size="small" kind="bare" onclick={() => (drafts.editing = '')}>{a('common.cancel')}</Button></div>
    </form>
  {/if}
{/snippet}

<div class="w-corps">
  <Title title={a('advanced.advancedSettings')} text={a('advanced.theDefaultValuesAreAlmost')} />
  <div class="w-col large">
    {#if app.status?.restart_pending}
      <div class="w-band redem" role="status">
        <Dot state="waiting" /><p>{a('advanced.oneSettingHasChangedIt')}</p>
        <Button size="small" disabled={stationBusy()} onclick={() => start('restart')}>{a('advanced.restartTheStation')}</Button>
      </div>
      <Confirm open={station.asking?.task === 'restart'} text={station.asking?.text ?? ''} yes={a('advanced.restartTheStation')} onyes={() => start('restart', true)} oncancel={() => (station.asking = null)} />
    {/if}
    {#if kyber.loaded}
      <h2>{a('advanced.pictureAndSound')}</h2>
      <ul class="w-liste reg">
        {#if pyro}
          <Row title={a('advanced.pyrowave')} text={pyroNo === 'tool' ? t('imageSound.pyrowaveTool') : a(pyroNo ? 'advanced.thisComputersGraphicsCardDoesnt' : 'advanced.aPictureFormatWithAlmost')}>
            {#if pyroNo}<span class="o-etat"><Dot state="off" />{a('advanced.notOffered')}</span>
            {:else}<Toggle label={a('advanced.pyrowave')} on={!!value('video.pyrowave')} onchange={(v) => setValues({ 'video.pyrowave': v })} />{/if}
          </Row>
        {/if}
        {#if micro}
          <Row id="micro" title={a('advanced.virtualMicrophone')} text={micro.state === 'unsupported' ? t('imageSound.micro.unsupported') : a('advanced.itReceivesTheMicrophoneOf')} notes={[micro.state === 'missing' && !cable && t('imageSound.micro.missing')]}>
            {#snippet below()}
              {#if micro?.state === 'missing' && micro.installable}
                <div class="act"><Button size="small" disabled={busy} onclick={installMicro}>{busy ? t('imageSound.micro.installing') : a('advanced.installVbCable')}</Button></div>
                <small>{a('advanced.vbCableByVbAudio')}</small>
              {/if}
            {/snippet}
            <span class="o-etat"><Dot state={micro.state === 'ready' ? 'on' : 'off'} />{micro.state !== 'ready' ? a('advanced.notInstalled') : cable ? a('advanced.vbCableInstalled') : micro.device}</span>
          </Row>
        {/if}
      </ul>
      <h2>{a('advanced.engine')}</h2>
      <ul class="w-liste reg">
        {#if options('video.encoder').length}
          <Row title={a('advanced.chipThatCompressesThePicture')} text={a('advanced.automaticTakesTheFastestGraphics')}>
            {#snippet below()}{@render back('video.encoder')}{/snippet}
            <Pick label={a('advanced.chipThatCompressesThePicture')} options={options('video.encoder')} value={value('video.encoder')} onpick={(v) => setValues({ 'video.encoder': v })} />
          </Row>
        {/if}
        {#if options('video.backend').length}
          <Row title={a('advanced.howTheScreenIsCaptured')} text={a('advanced.changeThisOnlyIfThe')}>
            {#snippet below()}{@render back('video.backend')}{/snippet}
            <Pick label={a('advanced.howTheScreenIsCaptured')} options={options('video.backend')} value={value('video.backend')} onpick={(v) => setValues({ 'video.backend': v })} />
          </Row>
        {/if}
        <Row title={a('advanced.minimumBitrate')} text={a('advanced.thePictureNeverDropsBelow')}>
          {#snippet below()}{@render number('rate', a('advanced.minimumBitrate'))}{/snippet}
          <span class="kn-code-text">{rate} Mbit/s</span><Button size="small" aria-expanded={drafts.editing === 'rate'} onclick={() => edit('rate')}>{a('common.edit')}<span class="kn-sr"> : {a('advanced.minimumBitrate')}</span></Button>
        </Row>
        <Row title={a('advanced.picturePort')} text={a('advanced.ifYouChangeItYou')}>
          {#snippet below()}{@render number('port', a('advanced.picturePort'))}{/snippet}
          <span class="kn-code-text">{String(value('network.port')).replace(/\B(?=(\d{3})+$)/g, ' ')}</span><Button size="small" aria-expanded={drafts.editing === 'port'} onclick={() => edit('port')}>{a('common.edit')}<span class="kn-sr"> : {a('advanced.picturePort')}</span></Button>
        </Row>
        <li class="w-fic">
          <div><b>{a('advanced.configurationFile')}</b><small>{a('advanced.forSettingsThatHaveNo')}</small></div>
          <Button size="small" aria-expanded={drafts.raw !== null} onclick={toggleFile}>{a(drafts.raw === null ? 'advanced.openTheFile' : 'advanced.closeTheFile')}</Button>
        </li>
      </ul>
      {#if drafts.raw !== null}
        <textarea class="w-code" rows="18" spellcheck="false" aria-label={a('advanced.configurationFile')} bind:value={drafts.raw}></textarea>
        {#if rawError}<p class="kn-error" role="alert">{rawError}</p>{/if}
        <div class="act"><Button disabled={busy || drafts.raw === drafts.original} onclick={() => saveFile()}>{a('common.save')}</Button><Button kind="bare" disabled={drafts.raw === drafts.original} onclick={() => (drafts.raw = drafts.original)}>{t('system.advanced.revert')}</Button></div>
        <Confirm open={newer !== null} {busy} text={t('cristal.advanced.newer')} yes={t('cristal.advanced.over')} onyes={() => saveFile(true)} oncancel={() => (newer = null)}>
          {#snippet also()}<Button size="small" onclick={() => ((drafts.original = drafts.raw = newer!), (newer = null))}>{t('cristal.advanced.take')}</Button>{/snippet}
        </Confirm>
      {/if}
    {/if}
  </div>
</div>

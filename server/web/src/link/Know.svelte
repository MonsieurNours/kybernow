<!--
  « Ce que ce navigateur sait faire » : ce qui marche ici, à moitié, ou seulement dans l'app. Les phrases des maquettes,
  corrigées par ce que ce navigateur a vraiment dit : décodage, touches, PyroWave, transport.
-->
<script lang="ts">
  import { Button, Icon, Logo, Surface } from '$cristal'
  import { t } from '../lib/i18n/index.svelte'
  import type { Info } from './backend'
  import { deviceName, hasKeyboardLock, type Mode } from './device'
  import type { CodecSupport } from './engine'
  import { micAvailable } from './micro.svelte'
  import { viaRelay, type Plan } from './plan'
  import { browserDecodes } from './pyrowave/state.svelte'
  import { w } from './text'

  let { open, from, codecs, info, plan, protocol, mode, onClose }: { open: boolean; from: () => Element | null | undefined; codecs: CodecSupport[] | null; info: Info | null; plan: Plan | null; protocol: 'kymux' | 'websocket' | null; mode: Mode; onClose: () => void } = $props()

  const device = { ...deviceName(), browser: deviceName().app.split(' · ')[0] }
  // Avec PyroWave (décodé par la page), ce que WebCodecs fait du format de repli.
  const codec = $derived(codecs?.find((c) => c.codec === (plan?.codec === 'pyrowave' ? (plan.fallbackCodec ?? 'h264') : (plan?.codec ?? 'h264'))))
  const software = $derived(!!codecs && !codec?.hardware)
  const works = $derived([w('oui.0'), w('oui.1'), ...(software ? [] : [w('oui.2')]), w('oui.3'), ...(info?.pyrowave && browserDecodes() ? [t('web.browser.pyrowave')] : [])])
  const half = $derived([
    ...(software ? [{ title: t('web.browser.software'), text: t('cristal.web.softwareText') }] : []),
    { title: w('si.0'), text: hasKeyboardLock ? w('altTabAndWorkIn') : t('web.browser.keysMenu') },
    ...(protocol === 'websocket' ? [{ title: t('web.settings.path'), text: t(viaRelay() ? 'web.browser.relay' : 'web.browser.websocket') }] : []),
    { title: w('si.1'), text: w('theBrowserDoesntSayHow') },
  ])
  const never = $derived([0, 1, 2, 3, 4].map((i) => (i === 1 && micAvailable() ? t('cristal.web.camera') : w(`refused.${i}`))))
</script>

<Surface {open} onclose={onClose} {from} labelledby="t-know" class="sheet-know" focus=".shut" items="header > *, section > *">
  <header>
    <div><h2 id="t-know">{w('whatThisBrowserCanDo')}</h2><p class="kn-second">{device.os === 'Mac' ? t('cristal.web.onMac', { browser: device.browser }) : device.name}</p></div>
    <button type="button" class="shut" aria-label={t('web.settings.close')} onclick={onClose}><Icon name="non" /></button>
  </header>
  <div class="know">
    <section>
      <h3>{w('worksHere')}</h3>
      <ul>{#each works as x (x)}<li><Icon name="ok" /><span>{x}</span></li>{/each}</ul>
      <h3>{w('partlyWorks')}</h3>
      <ul class="half">{#each half as x (x.title)}<li><Icon name="horloge" /><span><b>{x.title}</b><small>{x.text}</small></span></li>{/each}</ul>
    </section>
    <section class="not">
      <h3>{w('onlyInTheApp')}</h3>
      <ul>{#each never as x (x)}<li><Icon name="non" /><span>{x}</span></li>{/each}</ul>
      <div class="app"><Logo product="link" /><p>{w('theAppDoesAllOf')}</p><Button kind="primary" icon="telecharger" href="https://kybernow.app/" target="_blank" rel="noopener">{w('installKybernowLink')}</Button></div>
    </section>
  </div>
  <p class="kn-sr">{t('web.browser.display', { width: mode.width, height: mode.height, refresh: mode.refresh })}</p>
</Surface>

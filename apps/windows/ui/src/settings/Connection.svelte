<!-- « Connexion » : le délai de la dernière session, le chemin de l'image, la reprise après une coupure. -->
<script lang="ts">
  import { Dot, Icon } from '$cristal'
  import { lang } from '$cristal/texts'
  import { available } from '../cristal/available.svelte'
  import { directAllowed, duration, moment } from '../lib/api'
  import { t } from '../lib/i18n/index.svelte'
  import type { Room } from './model.svelte'
  import { page } from './page.svelte'
  import Row from './Row.svelte'
  import Scene from './Scene.svelte'
  import type { StationSettings } from './station.svelte'
  import { HALF_BOTTOM, HALF_TOP, mot, pic } from './scenes'

  let { room, station }: { room: Room; station?: StationSettings } = $props()
  const T = page.text
  const W = 922
  const last = $derived(room.computer.last?.median_ms != null ? room.computer.last : null)
  const nb = (n: number) => n.toLocaleString(lang() === 'en' ? 'en' : 'fr', { minimumFractionDigits: 1, maximumFractionDigits: 1 })
  const upper = (s: string) => s.replace(/^./, (x) => x.toUpperCase())
  /** La règle va de 0 à 20 ms, ou plus loin si la session était plus lente. */
  const end = $derived(Math.max(20, Math.ceil((last?.p95_ms ?? 0) / 10) * 10))
  const at = $derived((ms: number) => (Math.min(ms, end) / end) * W)
  const marks = $derived(
    [
      [6.25, '160 Hz'],
      [8.33, '120 Hz'],
      [16.67, '60 Hz'],
    ]
      // Une échelle longue serre les repères : celui dont le nom n'a plus sa place garde son trait seul.
      .map(([v, n], i, all) => `<path class="s-t" d="M${at(+v)} 26v16"/>${+v > 9 || at(+v) - (i ? at(+all[i - 1][0]) : 0) > (i ? 66 : 60) || (i === 1 && at(+v) > 60 && at(+all[0][0]) < 60) ? mot(at(+v) + (+v < 9 ? -6 : 6), 14, n, 'm', +v < 9 ? 'end' : 'start') : ''}`)
      .join('') + mot(0, 60, '0', 'm') + mot(W, 60, `${end} ms`, 'm', 'end'),
  )
  const sent = $derived(
    last
      ? [
          last.screens && last.screens > 1 ? t('stats.screens', { count: last.screens }) : null,
          last.width && last.height ? `${last.width} × ${last.height}` : null,
          last.refresh ? `${last.refresh} Hz` : null,
          last.codec,
          last.hdr ? 'HDR' : null,
          last.mbps ? `${last.mbps} Mbit/s` : null,
          last.route ? t(`relay.path_${last.route.transport}`) : null,
        ].filter(Boolean)
      : [],
  )
  // Pas autorisée dans Admin : grisée, sauf pour un appareil de confiance, qui l'autorise du même geste.
  const allowed = $derived(directAllowed(room.computer.info) || station?.all?.away?.direct === true)
  const grants = $derived(!allowed && station?.rights?.kind === 'open' && station.all?.away?.remote_access === true)
  // L'allumer d'ici l'autorise, ou vient de l'autoriser, pour tous les appareils ajoutés.
  const forAll = $derived(!directAllowed(room.computer.info) && station?.rights?.kind === 'open' && station.all?.away?.remote_access === true)
  const away = (direct: boolean) => {
    if (direct && !allowed) void station?.put('away', { direct: true })
    room.save({ direct })
  }
  // Directe, ou par le relais : ce que prend l'image aujourd'hui.
  const direct = $derived(!room.relayed)
  const way = $derived(direct ? 'local' : 'relais')
  const [a, b, m] = [54, W - 54, W / 2]
  const path = $derived(
    pic('ecran', 4, 56, 1.7, 'on') +
      pic('laptop', W - 45, 56, 1.7, 'on') +
      `<path class="c-f fl ${direct ? 'off' : 'r'}" d="M${a} 68L${a + 44} 24H${m - 26}"/><path class="c-f fl ${direct ? 'off' : 'r'}" d="M${m + 26} 24H${b - 44}L${b} 68"/><path class="c-f fl ${direct ? 'r' : 'off'}" d="M${a + 6} 82H${b - 6}"/>` +
      `<g class="${direct ? 'mort' : ''}" transform="translate(${m - 15} 9) scale(.62)"><path d="${HALF_TOP}" class="${direct ? 'c-mu' : 'c-pl'}"/><path d="${HALF_BOTTOM}" class="${direct ? 'c-mu' : 'c-cr'}"/></g>` +
      mot(m + 22, 46, T('path.noeud'), direct ? 'd' : 'g'),
  )
</script>

{#if last?.stages}<Scene kind="connexion" name={room.computer.name} here={String(page.names.moi)} x={{ stages: last.stages }} />{/if}
{#if last}
  <div class="rg-dern">
    <div class="rg-dt"><h4>{T('lastSession.0')}</h4><p>{[upper(moment(last.at)), duration(last.seconds), ...sent].join(' · ')}</p></div>
    <p class="rg-med"><b>{nb(last.median_ms!)}</b> ms <span>{T('scene.mediane')}</span></p>
    <svg viewBox="0 0 {W} 64" aria-hidden="true">
      <path class="s-t" d="M0 34H{W}" />
      {#if last.p95_ms != null}<path class="c-band" d="M{at(last.median_ms!)} 28H{at(last.p95_ms)}v12H{at(last.median_ms!)}z" />{/if}
      <path class="c-med" d="M{at(last.median_ms!)} 18V50" />
      {@html marks}
    </svg>
    <p>{#if last.p95_ms != null}{T('scene.sous', { latence: nb(last.p95_ms) })}.{' '}{/if}{T('lastSession.1')}</p>
  </div>
{/if}
<ul class="rg-ls">
  <Row id="chemin" large>
    <div class="rg-che">
      <svg viewBox="0 0 {W} 104" aria-hidden="true">{@html path}</svg>
      <p><Dot state="on" /><b>{T(`path.${way}`)}</b> <span>{T(`path.${way}T`, { relais: room.computer.relay_label || t('relay.default') })}{direct ? ` ${T('path.relaisA')}` : ''}</span></p>
    </div>
  </Row>
  {#if available.directPath && room.computer.info?.direct}
    <Row id="directe" on={!!room.s.direct && allowed} off={!allowed && !grants} help={allowed || grants ? undefined : T('path.adm', { n: room.computer.name })} onchange={away}>
      {#snippet more()}{#if forAll}<p class="rg-av">{T('path.tous')}</p>{/if}{/snippet}
    </Row>
  {/if}
  <Row id="invrelais"><span class="o-etat rg-fixe"><Icon name="cadenas" />{T('path.toujours')}</span></Row>
  <Row id="reconnexion" on={room.s.auto_reconnect} onchange={(auto_reconnect) => room.save({ auto_reconnect })} />
</ul>

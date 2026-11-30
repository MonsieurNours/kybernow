<!--
  Panneau « Statistiques » de la barre de session (docs/link-ui.md, « Barre de
  session »), sur le modèle de l'app Mac (SessionStats.swift) : la latence en
  grand, le trajet d'une image, la latence et le débit des 30 dernières
  secondes, les pertes, puis le chemin, le réseau, l'image, les mesures et le
  son. Sur Windows, il pend sous les mesures de la barre (une fenêtre à part).
-->
<script lang="ts">
  import Icon from './Icon.svelte'
  import FramePath from './FramePath.svelte'
  import type { Stats } from './api'
  import { ms } from './api'
  import { t } from './i18n/index.svelte'

  let {
    stats,
    seconds,
    losses,
    route,
    camera = null,
    onclose,
  }: {
    stats: Stats | null
    /** Les 30 dernières secondes, la plus récente à la fin. */
    seconds: Stats[]
    /** Pertes depuis le début de la session. */
    losses: { frames: number; packets: number }
    /** « Direct », « Par le relais », « Par le relais (TCP) ». */
    route: string
    /** La ligne « Caméra » (docs/webcam.md) ; nulle caméra éteinte. */
    camera?: string | null
    onclose: () => void
  } = $props()

  /** Durée d'une image au débit du moment (repère des courbes). */
  const budget = $derived(1000 / Math.max(30, stats?.fps || 60))
  const sum = (f: (s: Stats) => number) => seconds.reduce((a, s) => a + f(s), 0)
  const lost = $derived(sum((s) => s.lost_frames ?? 0))
  const packets = $derived(sum((s) => s.lost_packets ?? 0))
  const keyframes = $derived(sum((s) => s.keyframes ?? 0))

  const mbps = (v: number) => t('stats.mbps', { value: v >= 100 ? String(Math.round(v)) : ms(v, 1) })

  /** Une courbe de 30 s : `top` au moins, le repère `guide` en pointillé. */
  function curve(values: (number | null)[], floor: number) {
    const top = Math.max(floor, ...values.map((v) => v ?? 0))
    const n = values.length
    const pts = values
      .map((v, i) => (v == null ? null : `${n > 1 ? (i / (n - 1)) * 352 : 0},${38 - (v / top) * 36}`))
      .filter(Boolean)
      .join(' ')
    return { pts, y: (v: number) => 38 - (v / top) * 36 }
  }
  const latency = $derived(curve(seconds.map((s) => s.latency_ms), budget * 1.6))
  /** Le débit et, en trait, le débit visé (seconde par seconde, même échelle). */
  const bitrate = $derived(curve(seconds.map((s) => s.mbps ?? 0), Math.max(10, ...seconds.map((s) => s.target?.mbps ?? 0))))
  const targetPts = $derived(
    seconds
      .map((s, i) => (s.target ? `${seconds.length > 1 ? (i / (seconds.length - 1)) * 352 : 0},${bitrate.y(s.target.mbps)}` : null))
      .filter(Boolean)
      .join(' '),
  )

  const codec = $derived(stats?.decoder ?? '')
  /**
   * PyroWave (docs/link-ui.md « PyroWave ») : une image perdue est sautée ; « Images perdues » en part des images
   * des 30 dernières secondes (« 0,8 % »), et « Définition ramenée » quand l'app l'a baissée pour le débit.
   */
  const pyro = $derived(codec.startsWith('PyroWave'))
  const lostPct = $derived.by(() => {
    const shown = sum((s) => s.fps ?? 0)
    return lost + shown > 0 ? `${ms((lost * 100) / (lost + shown), 1)} %` : '—'
  })
  const imageLine = $derived(
    stats
      ? (stats.screens > 1 ? `${t('stats.screens', { count: stats.screens })} · ` : '') +
          t(stats.hdr ? 'stats.image_line_hdr' : 'stats.image_line', { width: stats.width, height: stats.height, format: codec, fps: stats.fps })
      : '',
  )
  const measures = $derived(
    stats?.measured_pct != null
      ? t('stats.measured', { pct: stats.measured_pct }) + ((stats.rejected ?? 0) > 0 ? ' · ' + t('stats.rejected', { count: stats.rejected ?? 0 }) : '')
      : '',
  )
  const sound = $derived(
    stats?.audio_buffer_ms != null && stats.audio_output_ms != null
      ? t('stats.sound_line', { buffer: `${ms(stats.audio_buffer_ms)} ms`, output: `${ms(stats.audio_output_ms)} ms` })
      : '',
  )
</script>

<section class="panel" aria-label={t('stats.title')}>
  <div class="head">
    <div class="lead">
      <span class="eyebrow">{t('stats.title')}</span>
      <div class="big">
        <span class="mono lit" class:none={stats?.latency_ms == null}>{stats?.latency_ms != null ? `${ms(stats.latency_ms)} ms` : '—'}</span>
        <span class="from">{t('stats.from_capture')}</span>
      </div>
    </div>
    <span class="mono keycap">{t('stats.shortcut')}</span>
    <button class="close" aria-label={t('bar.close_statistics')} title={t('bar.close_statistics') + t('bar.statistics_shortcut')} onclick={onclose}>
      <Icon name="x" size={14} stroke={2} />
    </button>
  </div>

  {#if !stats}
    <p class="wait">{t('stats.waiting')}</p>
  {:else}
    <FramePath chain={stats.chain} fps={stats.fps} />
    <hr />
    <div class="curves">
      <div class="curve">
        <div class="ctitle"><span>{t('stats.latency')}</span><span class="mono">{stats.latency_ms != null ? `${ms(stats.latency_ms)} ms` : '—'}</span></div>
        <svg viewBox="0 0 352 40" preserveAspectRatio="none" aria-hidden="true">
          <line x1="0" x2="352" y1={latency.y(budget)} y2={latency.y(budget)} class="guide" />
          <polyline points={latency.pts} class="line lit" />
        </svg>
        <span class="glabel mono">{t('stats.one_frame')} · {ms(budget)} ms</span>
      </div>
      <div class="curve">
        <div class="ctitle"><span>{t('stats.bitrate')}</span><span class="mono">{mbps(stats.mbps ?? 0)}</span></div>
        <svg viewBox="0 0 352 40" preserveAspectRatio="none" aria-hidden="true">
          {#if targetPts}<polyline points={targetPts} class="target" />{/if}
          <polyline points={bitrate.pts} class="line" />
        </svg>
        {#if stats.target}<div class="tline"><span>{stats.target.label}</span><span class="mono">{stats.target.text}</span></div>{/if}
      </div>
    </div>
    <hr />
    <div class="losses">
      <div class="lhead">
        <span class="eyebrow">{t('stats.losses')}</span>
        <span class="mono session">{t('stats.session_losses', { frames: losses.frames, packets: losses.packets })}</span>
      </div>
      <div class="tiles">
        {#each [{ v: lost, k: 'lost_frames' }, { v: packets, k: 'lost_packets' }, { v: keyframes, k: 'keyframes' }] as tile (tile.k)}
          <div class="tile" title={t(`stats.${tile.k}_help`)}>
            <span class="mono tv" class:alert={tile.v > 0} class:zero={tile.v === 0}>
              {#if tile.v > 0}<Icon name="warning" size={12} stroke={2} />{/if}{tile.v}
            </span>
            <span class="tl">{t(`stats.${tile.k}`)}</span>
          </div>
        {/each}
      </div>
    </div>
    <hr />
    <dl class="details">
      <dt>{t('stats.path')}</dt><dd>{route}</dd>
      <dt>{t('stats.network')}</dt><dd>{t('stats.round_trip', { ms: stats.rtt_ms != null ? `${ms(stats.rtt_ms)} ms` : '—' })}</dd>
      <dt>{t('stats.image')}</dt><dd>{imageLine}</dd>
      <!-- Toujours les cinq lignes de link-ui (TRANS-38) : « — » quand une mesure manque. -->
      <dt>{t('stats.measures')}</dt><dd>{measures || '—'}</dd>
      <dt>{t('stats.sound')}</dt><dd>{sound || '—'}</dd>
      {#if camera}<dt>{t('camera.camera')}</dt><dd>{camera}</dd>{/if}
      {#if pyro}<dt>{t('pyrowave.lost_frames')}</dt><dd class="mono">{lostPct}</dd>{/if}
      {#if pyro && stats.lowered}<dt>{t('stats.image')}</dt><dd>{stats.lowered}</dd>{/if}
    </dl>
  {/if}
</section>

<style>
  .panel {
    display: flex;
    flex-direction: column;
    gap: 16px;
    white-space: normal;
  }

  hr {
    width: 100%;
    margin: 0;
    border: 0;
    border-top: 1px solid rgb(255 255 255 / 0.08);
  }

  /* Le raccourci à côté du titre : la latence (« 10,8 ms », « 123,4 ms ») a toute la ligne du dessous. */
  .head {
    display: grid;
    grid-template-columns: 1fr auto auto;
    align-items: start;
    gap: 6px 12px;
  }

  .lead {
    display: contents;
  }

  .lead .eyebrow {
    padding-top: 5px;
  }

  .big {
    display: flex;
    grid-area: 2 / 1 / 3 / 3;
    align-items: baseline;
    gap: 10px;
  }

  .big .mono {
    font-size: 26px;
    font-weight: 500;
    white-space: nowrap;
  }

  /* Mesure en direct : chiffres allumés, comme sur Mac. */
  .lit {
    color: #c9c1ff;
    text-shadow:
      0 0 5px rgb(154 140 255 / 0.9),
      0 0 12px rgb(109 91 255 / 0.7);
  }

  .big .none {
    color: var(--faint);
    text-shadow: none;
  }

  .from {
    font-size: 11.5px;
    line-height: 1.3;
    color: var(--muted);
    white-space: pre;
  }

  .keycap {
    grid-area: 1 / 2;
    padding: 2px 7px;
    border-radius: 5px;
    background: rgb(255 255 255 / 0.08);
    font-size: 10.5px;
    color: var(--text);
    opacity: 0.8;
  }

  .close {
    grid-area: 1 / 3 / 3 / 4;
    width: 30px;
    height: 30px;
    display: grid;
    place-items: center;
    border: 0;
    border-radius: 50%;
    background: rgb(255 255 255 / 0.07);
    color: var(--muted);
  }

  .close:hover {
    color: var(--text);
    background: rgb(255 255 255 / 0.12);
  }

  .wait {
    margin: 0;
    font-size: 12.5px;
    color: var(--muted);
  }

  .curves {
    display: flex;
    flex-direction: column;
    gap: 14px;
  }

  .curve {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .ctitle {
    display: flex;
    justify-content: space-between;
    font-size: 12px;
    color: var(--muted);
  }

  .ctitle .mono {
    font-size: 11.5px;
    color: var(--text);
  }

  svg {
    width: 100%;
    height: 40px;
  }

  .line {
    fill: none;
    stroke: var(--faint);
    stroke-width: 1.5;
    vector-effect: non-scaling-stroke;
    stroke-linejoin: round;
  }

  .line.lit {
    stroke: var(--signal);
  }

  .guide {
    stroke: rgb(255 255 255 / 0.25);
    stroke-dasharray: 2 3;
    vector-effect: non-scaling-stroke;
  }

  /* Débit visé : un trait plus clair que la courbe, en tirets. */
  .target {
    fill: none;
    stroke: rgb(201 193 255 / 0.55);
    stroke-width: 1;
    stroke-dasharray: 4 3;
    vector-effect: non-scaling-stroke;
  }

  .tline {
    display: flex;
    justify-content: space-between;
    gap: 10px;
    font-size: 11px;
    color: var(--muted);
  }

  .tline .mono {
    font-size: 10.5px;
    color: var(--text);
    text-align: right;
  }

  .glabel {
    font-size: 10px;
    color: var(--faint);
  }

  .lhead {
    display: flex;
    justify-content: space-between;
    align-items: center;
    margin-bottom: 10px;
  }

  .session {
    font-size: 10.5px;
    color: var(--faint);
  }

  .tiles {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
  }

  .tile {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .tv {
    display: flex;
    align-items: center;
    gap: 5px;
    font-size: 17px;
    font-weight: 500;
    color: var(--text);
  }

  .tv.zero {
    color: var(--muted);
  }

  .tv.alert {
    color: var(--warn);
  }

  .tl {
    font-size: 11px;
    color: var(--muted);
  }

  .details {
    display: grid;
    grid-template-columns: auto 1fr;
    gap: 7px 14px;
    margin: 0;
    font-size: 12px;
  }

  .details dt {
    color: var(--muted);
  }

  .details dd {
    margin: 0;
    /* « 60 i/s » : jamais l'unité seule sur la seconde ligne. */
    text-wrap: balance;
    color: var(--text);
  }
</style>

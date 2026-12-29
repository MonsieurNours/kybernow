<!--
  La dernière session de ce navigateur (médiane, règle de trame, 95e centile, durée, ce qui a été transmis) et cet
  ordinateur (système, carte graphique, adresse, empreinte).
-->
<script lang="ts">
  import { onMount } from 'svelte'
  import { ago } from '../lib/format'
  import { i18n, t } from '../lib/i18n/index.svelte'
  import { backend, type Info } from './backend'
  import FrameRuler from './FrameRuler.svelte'
  import { loadLastSession } from './prefs'

  let { info }: { info: Info | null } = $props()

  const last = loadLastSession()
  let fingerprint = $state<string | null>(null)

  onMount(() => {
    backend
      .fingerprint()
      .then((f) => (fingerprint = f))
      .catch(() => {})
  })

  /** « 8,9 » en français, « 8.9 » en anglais. */
  const decimal = (v: number) => {
    const text = v >= 100 ? String(Math.round(v)) : v.toFixed(1)
    return i18n.lang === 'fr' ? text.replace('.', ',') : text
  }

  /** « 35 s », « 42 min », « 1 h 05 ». */
  function length(seconds: number): string {
    if (seconds < 60) return t('web.stats.seconds', { n: Math.round(seconds) })
    const m = Math.floor(seconds / 60)
    if (m < 60) return t('web.stats.minutes', { n: m })
    return t('web.stats.hours', { h: Math.floor(m / 60), m: String(m % 60).padStart(2, '0') })
  }

  /** Quatre premiers groupes de quatre de l'empreinte (`sha256:ab:cd:…`). */
  const shortFingerprint = $derived(
    fingerprint
      ? (fingerprint
          .replace(/^sha256:/, '')
          .replace(/:/g, '')
          .toUpperCase()
          .match(/.{1,4}/g)
          ?.slice(0, 4)
          .join(' ') ?? '')
      : '',
  )
</script>

<div class="set">
  <div>
    <b>{t('web.stats.last')}{#if last}{' · '}{length(last.duration)} · {ago(last.endedAt)}{/if}</b>
    {#if last}<p>{decimal(last.median)} ms {t('web.stats.median')}{#if last.p95 !== null}{' · '}{t('web.stats.p95', { ms: `${decimal(last.p95)} ms` })}{/if}</p><p>{last.width} × {last.height} · {last.refresh} Hz · {last.codec} · {last.mbps} Mbit/s</p>
    {:else}<p>{t('web.stats.none')}</p>{/if}
    <p>{t('web.stats.help')}</p>
  </div>
</div>
{#if last}<div class="legacy ruler"><FrameRuler median={last.median} p95={last.p95} {decimal} /></div>{/if}
<dl class="facts">
  {#if info?.os}<div><dt>{t('web.stats.system')}</dt><dd>{info.os}</dd></div>{/if}
  {#if info?.gpu}<div><dt>{t('web.stats.gpu')}</dt><dd>{info.gpu}</dd></div>{/if}
  <div><dt>{t('web.stats.address')}</dt><dd class="kn-code-text">{location.host}</dd></div>
  {#if shortFingerprint}<div><dt>{t('web.stats.fingerprint')}</dt><dd class="kn-code-text">{shortFingerprint}</dd></div>{/if}
</dl>

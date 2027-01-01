<!-- « Image » : les profils, ce qu'ils choisissent, puis ce qui vaut pour tous ; à côté, ce que ça change. -->
<script lang="ts">
  import { Button, Choice, Toggle } from '$cristal'
  import { lang, tx, txs } from '$cristal/texts'
  import { available } from '../cristal/available.svelte'
  import { t } from '../lib/i18n/index.svelte'
  import { arrows } from './arrows'
  import Fold from './Fold.svelte'
  import Glass from './Glass.svelte'
  import { lookOf } from './glass'
  import { fromSlider, ranks, topRate, toSlider, type Codec, type Colours, type Profile, type Room } from './model.svelte'
  import { page } from './page.svelte'
  import Profiles from './Profiles.svelte'
  import Row from './Row.svelte'
  import { WINDOWS } from './scenes'

  let { room, ontest }: { room: Room; ontest: (from: HTMLElement) => void } = $props()
  const T = page.text
  const LABEL: Record<Codec, string> = { hevc: 'HEVC', h264: 'H.264', av1: 'AV1', pyrowave: 'PyroWave' }
  const num = (n: number) => n.toLocaleString(lang() === 'en' ? 'en' : 'fr')
  const names = $derived(txs('settings', 'profils.noms'))
  const screen = $derived({ width: room.thisPc?.width ?? 1920, height: room.thisPc?.height ?? 1080 })

  // ── Profil ────────────────────────────────────────────────────────────────
  function pick(v: Profile, el: HTMLElement) {
    if (v !== 'auto') room.pick(v)
    else if (room.auto) void room.applyAuto()
    else ontest(el)
    view = v === 'bureau' ? 1 : 0
  }

  // ── Format ────────────────────────────────────────────────────────────────
  const base = $derived(room.base?.codec ?? 'hevc')
  const pyroAuto = $derived(base === 'pyrowave' ? 2 : (room.s.profile === 'max' || room.s.profile === 'auto') && !room.why('pyrowave') && room.link !== 'cable' ? 1 : 0)
  const formats = $derived([
    { value: null, label: 'Auto', help: pyroAuto ? T(`formats.autoT.${pyroAuto}`) : T('formats.autoT.0').replace('HEVC', LABEL[base]), why: null },
    ...(['hevc', 'h264', 'av1', 'pyrowave'] as const).map((c) => {
      const why = room.why(c)
      const no = why === 'device' ? t(c === 'pyrowave' ? 'pyrowave.cannot_decode' : c === 'av1' ? 'settings.format_av1_no' : 'settings.format_hevc_no', { device: t('pyrowave.this_device') }) : T(c === 'av1' ? (room.mac ? 'formats.av1Mac' : 'formats.av1Non') : 'formats.pyroNon')
      return { value: c, label: LABEL[c], help: why ? no : T(`formats.${c}`), why }
    }),
  ])
  const formatWarn = $derived(room.codec === 'pyrowave' && room.link !== 'cable' ? T(`formats.${room.link === 'relay' ? 'relais' : 'wifi'}`) : '')

  // ── Débit ─────────────────────────────────────────────────────────────────
  let draft = $state<number | null>(null)
  const top = $derived(topRate(room.codec))
  const rate = $derived(draft ?? room.mbps)
  /** Ce que le réseau a tenu pendant le test, s'il a été fait par le même chemin. */
  const measured = $derived.by(() => {
    const m = room.auto?.measures as { link?: string; bandwidth?: { mbps: number } } | undefined
    const same = m?.link === room.link || room.wired == null
    return m?.bandwidth && same ? Math.round(m.bandwidth.mbps) : null
  })
  const tested = $derived(room.auto ? new Date(room.auto.at * 1000).toLocaleDateString(lang() === 'en' ? 'en-GB' : 'fr-FR', { day: 'numeric', month: 'long' }) : '')
  const marks = $derived(top > 500 ? [5, 50, 250, 1000, 2500] : [5, 20, 50, 100, 250, 500])
  const rateWarn = $derived(measured != null && rate > measured ? T('debit.trop') : room.link === 'wifi' && room.codec !== 'pyrowave' && rate > 300 ? T('debit.exces') : '')
  const advised = $derived(room.plan && room.s.mbps != null ? (room.plans[room.s.profile]?.mbps ?? null) : null)
  const rateNote = $derived(room.s.mbps != null || draft != null ? T('debit.main') : room.s.codec ? T('debit.pour', { p: LABEL[room.codec] }) : T('debit.choisi', { p: names[['jeu', 'bureau', 'max', 'auto'].indexOf(room.s.profile)] }))

  // ── Couleurs ──────────────────────────────────────────────────────────────
  const COLOURS: Colours[] = ['standard', 'sharp', 'hdr']
  const colourNo = $derived(room.codec === 'h264' ? T('couleursNon.h264') : room.codec === 'av1' ? T('couleursNon.av1') : room.sharpWhy === 'device' ? t('settings.sharp_text_help') : '')
  const colours = $derived(COLOURS.filter((c) => c !== 'hdr' || room.hdr?.shown).map((value) => ({ value, label: T(`value.couleurs.${COLOURS.indexOf(value)}`), why: value === 'sharp' && room.sharpWhy ? colourNo : value === 'hdr' && !room.hdr?.available ? (room.hdr?.reason ?? colourNo) : undefined })))
  const colourHelp = $derived([T(`couleursT.${COLOURS.indexOf(room.colours)}`), room.codec === 'h264' || room.codec === 'av1' ? colourNo : ''].filter(Boolean).join(' '))

  // ── Définition ────────────────────────────────────────────────────────────
  type Size = 'match' | 'window' | 'max4k' | 'custom'
  const size = $derived<Size>(room.s.window ? 'window' : room.s.custom ? 'custom' : room.s.max_4k ? 'max4k' : 'match')
  const sizes = $derived<{ value: Size; label: string }[]>([
    { value: 'match', label: T('value.def.0') },
    ...(available.followsWindow ? [{ value: 'window' as const, label: T('value.def.3') }] : []),
    { value: 'max4k', label: T('value.def.1') },
    { value: 'custom', label: T('value.def.2') },
  ])
  function resize(v: Size) {
    if (v === 'custom') room.save({ window: false, custom: { width: 1920, height: 1080, refresh: room.s.custom?.refresh ?? room.thisPc?.refresh ?? 60 } })
    else room.save({ window: v === 'window', custom: null, max_4k: v === 'max4k' })
  }
  const PRESETS = [
    ['1080p', 1920, 1080],
    ['1440p', 2560, 1440],
    ['4K', 3840, 2160],
  ] as const
  const typed = (e: Event) => Math.round(Number((e.currentTarget as HTMLInputElement).value))

  /** La netteté, tant que le curseur est tenu. */
  let held = $state<number | null>(null)

  // ── Ce que ça change ──────────────────────────────────────────────────────
  let view = $state<0 | 1>(0)
  $effect.pre(() => {
    if (room.s.profile === 'bureau') view = 1
  })
  const shown = $derived({ width: room.plan?.width ?? screen.width, height: room.plan?.height ?? screen.height, refresh: room.plan?.refresh ?? 60, mbps: rate || 1 })
  const sharp = $derived(room.colours === 'sharp')
  const r = $derived(ranks(shown, room.codec, sharp, room.reliable, screen, measured, room.link))
  const bits = $derived(((shown.mbps * 1e6) / (shown.width * shown.height * shown.refresh)) * { hevc: 1, h264: 0.65, av1: 1.25, pyrowave: 0.45 }[room.codec])
  const look = $derived(lookOf(bits, sharp, Math.min(1, Math.sqrt((shown.width * shown.height) / (screen.width * screen.height)))))
  const words = $derived(view ? t('settings.sample_words').split('|') : null)
  const most = $derived(Math.max(shown.mbps, measured ?? 0, 100) * 1.12)
</script>

<Profiles {room} onpick={pick} />
<div class="rg-deux">
  <div>
    <h3 class="rg-gt">{T('groupes.0')}</h3>
    <ul class="rg-ls serre">
      <Row id="codec" large>
        <div class="rg-fmt" role="radiogroup" tabindex="-1" aria-label={T('setting.codec.label')} onkeydown={arrows}>
          {#each formats as f (f.label)}
            {@const on = f.value === room.s.codec}
            <button type="button" role="radio" aria-checked={on} tabindex={on ? 0 : -1} aria-disabled={!!f.why || undefined} onclick={() => !f.why && room.format(f.value)}><i></i><b>{f.label}</b><span>{f.help}</span></button>
          {/each}
        </div>
        {#if formatWarn}<p class="rg-av">{formatWarn}</p>{/if}
        {#if room.codec === 'pyrowave' || room.codec === 'av1'}<p class="rg-nb">{T('formats.video')}</p>{/if}
      </Row>
      <Row id="debit" large>
        <div class="rg-deb">
          <p class="rg-val">
            <output>{num(rate)}</output> Mbit/s<span>{rateNote}</span>
            {#if room.s.mbps != null}<button type="button" class="lien" onclick={() => room.save({ mbps: null })}><span>{T('debit.reprendre', { x: num(advised ?? room.mbps) })}</span></button>{/if}
          </p>
          <div class="rg-cur" style:--p="{toSlider(rate, top) / 10}%" style:--l="{measured != null && measured < top ? toSlider(measured, top) / 10 : 100}%">
            <i class="rg-piste"></i>
            <input
              type="range"
              min="0"
              max="1000"
              value={toSlider(rate, top)}
              aria-label={T('setting.debit.label')}
              aria-valuetext="{rate} Mbit/s"
              oninput={(e) => (draft = fromSlider(Number(e.currentTarget.value), top))}
              onchange={() => {
                if (draft != null) room.save({ mbps: draft })
                draft = null
              }}
            />
            <span class="rg-grad" aria-hidden="true">{#each marks as m (m)}<i style:left="{toSlider(m, top) / 10}%">{num(m)}</i>{/each}</span>
          </div>
          <p class="rg-av" hidden={!rateWarn}>{rateWarn}</p>
          <div class="rg-lim">
            <p>{#if measured != null}<b>{T('debit.limite', { x: num(measured) })}</b><span>{T('debit.limiteD', { date: tested })}</span>{:else}<span>{T('debit.jamais')}</span>{/if}</p>
            <Button size="small" onclick={(e) => ontest(e.currentTarget)}>{T(measured != null ? 'debit.refaire' : 'debit.tester')}</Button>
          </div>
        </div>
      </Row>
      <Row id="couleurs" large>
        <Choice label={T('setting.couleurs.label')} options={colours} value={room.colours} onpick={(c) => (room.colour(c), (view = c === 'sharp' ? 1 : 0))} />
        <p class="rg-eff1">{colourHelp}</p>
      </Row>
      <Row id="transport" large>
        <Choice label={T('setting.transport.label')} options={[0, 1].map((value) => ({ value, label: T(`value.transport.${value}`) }))} value={room.reliable ? 1 : 0} onpick={(v) => room.transport(v === 1)} />
        <p class="rg-eff1">{T(`transportT.${room.reliable ? 1 : 0}`)}</p>
      </Row>
    </ul>
    <h3 class="rg-gt">{T('groupes.1')}</h3>
    <ul class="rg-ls serre">
      <Row id="adaptatif" help="{T('setting.adaptatif.help')}{room.codec === 'pyrowave' ? ` ${T('debit.pause')}` : ''}" on={room.s.adaptive ?? true} onchange={(adaptive) => room.save({ adaptive })} />
      <Row id="def" large>
        <Choice label={T('setting.def.label')} options={sizes} value={size} onpick={resize} />
        {#snippet more()}
          <Fold open={!!room.s.custom}>
            {@const c = room.s.custom}
            <div class="rg-sur">
              <label class="champ"><span>{T('customResolution.width')}</span><input class="mono" inputmode="numeric" value={c?.width} onchange={(e) => room.size({ width: typed(e) })} /></label>
              <label class="champ"><span>{T('customResolution.height')}</span><input class="mono" inputmode="numeric" value={c?.height} onchange={(e) => room.size({ height: typed(e) })} /></label>
              <label class="champ"><span>{t('settings.refresh')}</span><input class="mono" inputmode="numeric" value={c?.refresh} onchange={(e) => room.size({ refresh: typed(e) })} /></label>
              {#each PRESETS as [name, width, height] (name)}<Button size="small" onclick={() => room.size({ width, height })}>{name}</Button>{/each}
              <p>{T('customResolution.aide')}</p>
            </div>
          </Fold>
          {#if available.followsWindow}
            <Fold open={!!room.s.window}>
              <div class="rg-fen"><ul>{#each WINDOWS as w, i (i)}<li>{@html w}<b>{T(`windowSize.${i}.0`)}</b><span>{T(`windowSize.${i}.1`)}</span></li>{/each}</ul><p>{T('windowSizeNote')}</p></div>
            </Fold>
          {/if}
        {/snippet}
      </Row>
      {#if available.sharpUpscale}
        {@const d = { on: room.upscale.on, sharpness: held ?? room.upscale.sharpness }}
        <Row id="agrandir" on={d.on} onchange={(upscale) => room.save({ upscale })}>
          {#snippet more()}
            <div class="rg-agr">
              <div class="rg-agv"><Glass width={540} height={158} upscale={d} picture={room.computer.preview} text={words} name={T('upscaling.avant')} here={T(d.on ? 'upscaling.apres' : 'upscaling.avant')} label={T('upscaling.aria')} beam={2} /></div>
              <p>{room.upscale.held ? room.upscale.held : room.s.window ? T('upscaling.fen') : room.info?.upscale_why ? (shown.width < screen.width ? room.info.upscale_why : T('upscaling.rien')) : T(d.on ? 'upscaling.etat' : 'upscaling.coupe', { a: `${shown.width} × ${shown.height}`, b: `${screen.width} × ${screen.height}` })}</p>
            </div>
          {/snippet}
        </Row>
        <Row id="nettete" large off={!d.on}>
          <div class="rg-cur sec" style:--p="{d.sharpness}%" style:--l="100%"><i class="rg-piste"></i><input type="range" min="0" max="100" step="5" value={d.sharpness} aria-label={T('setting.nettete.label')} aria-valuetext="{d.sharpness} %" oninput={(e) => (held = Number(e.currentTarget.value))} onchange={(e) => (room.save({ sharpness: Number(e.currentTarget.value) }), (held = null))} /></div>
          <output class="rg-pc">{d.sharpness}{lang() === 'en' ? '%' : '\u00a0%'}</output>
        </Row>
      {/if}
      {#if available.frameRate}<Row id="hz" large><Choice label={T('setting.hz.label')} options={['match', '60', '30'].map((value, i) => ({ value, label: T(`value.hz.${i}`) }))} value={room.drawn.rate} onpick={(v) => (room.drawn.rate = v)} /></Row>{/if}
      <Row id="sync" large>
        <Choice label={T('setting.sync.label')} options={[0, 1].map((value) => ({ value, label: T(`value.sync.${value}`) }))} value={room.s.vsync ? 0 : 1} onpick={(v) => room.save({ vsync: v === 0 })} />
      </Row>
      <Row id="vus" large off={room.info ? !room.info.enabled : false}>
        <Choice label={T('setting.vus.label')} options={(['auto', 'this', 'all'] as const).map((value, i) => ({ value, label: T(`value.vus.${i}`) }))} value={room.info?.shown ?? room.s.displays} onpick={(displays) => room.save({ displays })} />
      </Row>
      <Row id="garder" on={room.s.keep_last_image} onchange={(keep_last_image) => room.save({ keep_last_image })} />
      {#if !room.s.virtual_display}
        <!-- Coupé dans une version d'avant : de quoi le rallumer. Il se règle maintenant sur l'ordinateur. -->
        <Row id="virtuel-ici" title={t('settings.virtual')} help={t('settings.virtual_help')} on={false} onchange={(virtual_display) => room.save({ virtual_display })} />
      {/if}
    </ul>
  </div>
  <aside>
    <Glass width={346} height={226} {look} picture={room.computer.preview} text={words} name={room.computer.name} here={T('comparison.ici')} label={T('comparison.aria')} beam={1.4 + Math.log2(Math.max(5, shown.mbps) / 5) * 0.42} hdr={room.colours === 'hdr' && !view} />
    <div class="rg-vues">
      <Choice label={T('comparison.aria')} options={[0, 1].map((value) => ({ value, label: T(`comparison.vues.${value}`) }))} value={view} onpick={(v) => (view = v as 0 | 1)} />
      <p>{T('comparison.note')}</p>
    </div>
    <div class="rg-effets">
      <h4 class="rg-ett">{T('effets.titre')}</h4>
      <dl class="rg-eff">
        {#each [{ k: 'net', n: r.net, w: `netT.${r.net - 1}`, bad: false }, { k: 'delai', n: r.delay, w: `delaiT.${r.words}`, bad: r.over }] as e (e.k)}
          <div>
            <dt>{T(`effets.${e.k}`)}</dt>
            <dd>
              <span class="rg-f5" class:mal={e.bad} aria-hidden="true">{#each [1, 2, 3, 4, 5] as i (i)}<i class:on={i <= e.n}></i>{/each}</span><span class="kn-sr">{T('effets.rang', { a: e.n })}</span>
              <p>{T(`effets.${e.w}`)}</p>
            </dd>
          </div>
        {/each}
        <div>
          <dt>{T('effets.debit')}</dt>
          <dd>
            <span class="rg-jauge" class:mal={r.over} aria-hidden="true"><i style:width="{((shown.mbps / most) * 100).toFixed(1)}%"></i>{#if measured != null}<b style:left="{((measured / most) * 100).toFixed(1)}%"></b>{/if}</span>
            <p>{measured != null && r.over ? T('debit.trop') : T(`effets.debitT.${r.rate}`)}</p>
          </dd>
        </div>
      </dl>
    </div>
  </aside>
</div>

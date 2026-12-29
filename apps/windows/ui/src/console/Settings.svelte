<!--
  Les réglages d'une console : l'image demandée, le clavier et la souris qui tiennent lieu de manette, la manette, les
  comptes associés. L'image vaut pour la partie suivante, les touches tout de suite.
-->
<script lang="ts">
  import { onDestroy, onMount, tick, untrack } from 'svelte'
  import { Button, Choice, Icon, Toggle, type IconName } from '$cristal'
  import { BlockThumb } from '$cristal/thumb'
  import { lang, tx } from '$cristal/texts'
  import { cascade, swap } from '../../../../../brand/v3/produits/web/mouvement.js'
  import Caption from '../cristal/Caption.svelte'
  import { codeToUsage, invoke, ms, psAccountName, psActions, psAutoBitrate, psBind, psCurves, psInputsOf, psMouseButton, psSameInput, psStatusText, psTarget, psUnbind, type PsConsole, type PsFound, type PsInput, type PsLayout, type PsSettings, type PsSettingsView } from '../lib/api'
  import { t } from '../lib/i18n/index.svelte'
  import Fold from '../settings/Fold.svelte'
  import PadDrawing from './PadDrawing.svelte'

  type Rubric = 'picture' | 'keys' | 'controller' | 'console'
  let { console: target, theme, start = 'picture', onclose, onpair, onremoved, fake = null }: {
    console: PsConsole
    theme: string
    start?: Rubric
    onclose: () => void
    onpair: (console: PsFound) => void
    onremoved: () => void
    /** La vitrine : des réglages tout prêts. */
    fake?: PsSettingsView | null
  } = $props()
  const g = (k: string, v = {}) => tx('games', `settings.${k}`, v)
  const c = (k: string, v = {}) => tx('games', `common.${k}`, v)
  const id = untrack(() => target.id)

  let view = $state<PsSettingsView | null>(untrack(() => fake))
  let error = $state<string | null>(null)
  if (!untrack(() => fake)) invoke<PsSettingsView>('ps_settings', { id }).then((v) => (view = v), (e) => (error = String(e)))
  const s = $derived(view?.settings ?? null)
  const l = $derived(view?.layout ?? null)
  const ps4 = $derived(target.model === 'PS4')

  const RUBRICS: { id: Rubric; icon: IconName; title: string }[] = [
    { id: 'picture', icon: 'ecran', title: 'picture' },
    { id: 'keys', icon: 'clavier', title: 'keyboardAndMouse' },
    { id: 'controller', icon: 'pad', title: 'controller' },
    { id: 'console', icon: 'reglages', title: 'console' },
  ]
  let rubric = $state<Rubric>(untrack(() => start))
  let sheet: HTMLElement
  let main: HTMLElement
  function go(to: Rubric) {
    if (to === rubric) return
    const rank = (x: Rubric) => RUBRICS.findIndex((r) => r.id === x)
    const direction = rank(to) > rank(rubric) ? 1 : -1
    stopCatch()
    sure = false
    main.scrollTop = 0
    swap(sheet, () => (rubric = to), { direction, items: ':scope>*' })
  }
  onMount(() => cascade(sheet.children))

  // ── Garder ────────────────────────────────────────────────────────────────
  // À la suite : le dernier état gagne toujours.
  let saving: Promise<unknown> = Promise.resolve()
  const keep = (what: () => Promise<unknown>) => void (saving = saving.then(what).catch((e) => (error = String(e))))
  function save(patch: Partial<PsSettings>) {
    if (!view) return
    view.settings = { ...view.settings, ...patch }
    const settings = $state.snapshot(view.settings)
    keep(() => invoke('ps_save_settings', { id, settings }))
  }
  function saveLayout(layout: PsLayout) {
    if (!view) return
    view.layout = layout
    const kept = $state.snapshot(layout)
    keep(() => invoke('ps_save_layout', { id, layout: kept }))
  }
  async function byDefault() {
    stopCatch()
    try {
      const layout = await invoke<PsLayout>('ps_default_layout', { id })
      if (view) view.layout = layout
    } catch (e) {
      error = String(e)
    }
  }

  // ── Les valeurs ───────────────────────────────────────────────────────────
  // Un curseur suit le doigt et ne s'enregistre qu'au lâcher.
  let draft = $state<{ key: string; value: number } | null>(null)
  const shown = (key: string, value: number) => (draft?.key === key ? draft.value : value)
  const percent = (n: number) => t('ps.percent', { n: Math.round(n) })
  const SIZES = ['auto', 'p1080', 'p720', 'p540', 'p360'] as const
  const mbps = $derived(s ? Math.round((s.bitrate_kbps ?? psAutoBitrate(s.resolution)) / 1000) : 15)
  const curve = $derived(l ? psCurves.reduce((best, x, i) => (Math.abs(x - l.curve) < Math.abs(psCurves[best] - l.curve) ? i : best), 2) : 2)
  const formatHelp = $derived(ps4 ? g('thePs4OnlySendsH') : s?.codec === 'h264' ? g('noHdr') : s?.codec === 'h265' ? g('sharperThanH264At') : g('h265IfThisDevice'))

  // ── Les touches ───────────────────────────────────────────────────────────
  const GROUPS = [
    ['left_stick_up', 'left_stick_down', 'left_stick_left', 'left_stick_right', 'l3'],
    ['cross', 'circle', 'square', 'triangle', 'l1', 'r1'],
    ['l2', 'r2'],
    ['dpad_up', 'dpad_down', 'dpad_left', 'dpad_right'],
    ['options', 'create', 'ps', 'touchpad'],
    ['r3', ...psActions.filter((a) => a.startsWith('right_stick'))],
  ]
  function nameOf(i: PsInput) {
    if ('mouse' in i) return i.mouse === 0 ? t('ps.click_left') : i.mouse === 1 ? t('ps.click_right') : i.mouse === 2 ? t('ps.click_middle') : t('ps.mouse_button', { n: i.mouse + 1 })
    return view?.key_names[String(i.key)] ?? t('ps.key_n', { n: i.key })
  }
  /** La commande dont on parle, sur le dessin comme dans la liste. */
  let aim = $state<string | null>(null)
  let list: HTMLElement | undefined = $state()
  function reveal(action: string) {
    aim = action
    list?.querySelector(`[data-k="${action}"]`)?.scrollIntoView({ block: 'nearest', behavior: matchMedia('(prefers-reduced-motion: reduce)').matches ? 'auto' : 'smooth' })
  }
  /** Le nom d'une action, celui du cœur. */
  const actionName = (a: string) => t(`ps.action.${a}`)

  let waiting = $state<{ action: string; replacing: PsInput | null } | null>(null)
  let moved = $state('')
  const waitsFor = (action: string, i: PsInput | null) => !!waiting && waiting.action === action && (waiting.replacing && i ? psSameInput(waiting.replacing, i) : waiting.replacing === i)
  let forget: ReturnType<typeof setTimeout> | undefined
  function listenFor(action: string, replacing: PsInput | null) {
    stopCatch()
    clearTimeout(forget)
    waiting = { action, replacing }
    aim = action
    moved = ''
    // Après ce clic : le suivant est la touche cherchée.
    setTimeout(() => {
      if (!waiting) return
      addEventListener('keydown', onkey, true)
      addEventListener('mousedown', onmouse, true)
      addEventListener('contextmenu', swallow, true)
      addEventListener('auxclick', swallow, true)
      addEventListener('click', swallow, true)
    })
  }
  function stopCatch() {
    waiting = null
    removeEventListener('keydown', onkey, true)
    removeEventListener('mousedown', onmouse, true)
    // Le clic qui finit la saisie n'ouvre pas de menu et ne choisit rien d'autre.
    clearTimeout(forget)
    forget = setTimeout(() => {
      removeEventListener('contextmenu', swallow, true)
      removeEventListener('auxclick', swallow, true)
      removeEventListener('click', swallow, true)
    }, 300)
  }
  onDestroy(stopCatch)
  function swallow(e: Event) {
    e.preventDefault()
    e.stopPropagation()
  }
  async function caught(input: PsInput | 'remove' | 'cancel') {
    const w = waiting
    stopCatch()
    if (!w || !l) return
    if (input === 'remove') {
      if (w.replacing) saveLayout(psUnbind(l, w.replacing, w.action))
    } else if (input !== 'cancel') {
      // Une touche ne sert qu'une fois : on dit d'où elle vient.
      const before = l.bindings.find(([i, a]) => psSameInput(i, input) && a !== w.action)
      if (before) moved = g('wasOnItHasMoved', { t: nameOf(input), x: actionName(before[1]) })
      saveLayout(psBind(l, input, w.action, w.replacing))
    }
    await tick()
    list?.querySelector<HTMLElement>(`[data-k="${w.action}"] button`)?.focus({ preventScroll: true })
  }
  function onkey(e: KeyboardEvent) {
    swallow(e)
    if (e.repeat) return
    if (e.code === 'Escape') return void caught('cancel')
    if (e.code === 'Backspace') return void caught('remove')
    const usage = codeToUsage[e.code]
    if (usage != null) void caught({ key: usage })
  }
  function onmouse(e: MouseEvent) {
    swallow(e)
    const b = psMouseButton(e.button)
    if (b != null) void caught({ mouse: b })
  }

  // ── La console ────────────────────────────────────────────────────────────
  let sure = $state(false)
  async function remove() {
    try {
      await invoke('ps_remove', { id })
      onremoved()
    } catch (e) {
      error = String(e)
    }
  }
</script>

<svelte:window onkeydown={(e) => e.key === 'Escape' && !e.defaultPrevented && onclose()} />

{#snippet slider(key: string, label: string, value: number, min: number, max: number, by: number, text: string, done: (v: number) => void)}
  <span class="slide">
    <input type="range" {min} {max} step={by} {value} aria-label={label} aria-valuetext={text} style:--p="{((value - min) / (max - min)) * 100}%" oninput={(e) => (draft = { key, value: +e.currentTarget.value })} onchange={(e) => ((draft = null), done(+e.currentTarget.value))} />
    <output>{text}</output>
  </span>
{/snippet}
{#snippet line(title: string, help: string)}<div><b>{title}</b>{#if help}<p>{help}</p>{/if}</div>{/snippet}

<div class="kn ps-settings" data-theme={theme} data-tint="rubis">
  <Caption glass={false} />
  <nav aria-label={c('settingsFor', { n: target.name })}>
    <span class="back"><Button kind="bare" size="small" icon="retour" onclick={onclose}>{c('back')}</Button></span>
    <div class="who"><span class="stele" class:off={target.status === 'offline'}><BlockThumb tint="rubis" /></span><h1>{target.name}</h1><p>{target.model} · {psStatusText(target)}</p></div>
    {#each RUBRICS as r (r.id)}<button type="button" class="rubric" aria-current={rubric === r.id ? 'page' : undefined} onclick={() => go(r.id)}><Icon name={r.icon} /><span>{g(r.title)}</span></button>{/each}
  </nav>
  <main tabindex="-1" bind:this={main}>
    <div class="page" bind:this={sheet}>
      {#if rubric === 'picture'}
        <h2>{g('picture')}</h2>
        <p class="lead">{g('theConsoleSends1080pAt')}</p>
      {:else if rubric === 'keys'}
        <h2>{g('keyboardAndMouse')}</h2>
        <p class="lead">{g('theKeyboardAndMouseStand')}</p>
      {:else if rubric === 'controller'}
        <h2>{g('controller')}</h2>
        <p class="lead">{g('forTheDualsenseHdHaptics')}</p>
      {:else}<h2>{g('console')}</h2>{/if}
      {#if error}<p class="error" role="alert">{error}</p>{/if}

      {#if rubric === 'console'}
        <h3>{g('pairedAccounts')}</h3>
        <ul class="accounts">{#each target.accounts as a (a.id)}<li><Icon name="accounts" /><b>{psAccountName(a)}</b></li>{/each}</ul>
        <span class="more"><Button size="small" icon="plus" onclick={() => onpair(psTarget(target))}>{g('pairWithAnotherAccount')}</Button></span>
        <div class="end">
          {#if sure}
            <div class="sure" role="alert"><b>{g('removeFromThisDevice', { n: target.name })}</b><p>{g('youCanPairItAgain')}</p><div class="acts"><span class="danger"><Button onclick={remove}>{tx('games', 'accounts.remove')}</Button></span><Button onclick={() => (sure = false)}>{c('cancel')}</Button></div></div>
          {:else}<span class="danger"><Button kind="bare" icon="corbeille" onclick={() => (sure = true)}>{g('removeThisConsole')}</Button></span>{/if}
        </div>
      {:else if s && l}
        {#if rubric === 'picture'}
          <div class="line">{@render line(g('resolution'), g(s.resolution === 'auto' ? 'theHighestTheConsoleAccepts' : 'lessDetailButLessBitrate'))}<Choice label={g('resolution')} options={SIZES.map((value) => ({ value, label: value === 'auto' ? g('auto') : `${value.slice(1)}p` }))} value={s.resolution} onpick={(resolution) => save({ resolution })} /></div>
          <div class="line">{@render line(g('framesPerSecond'), '')}<Choice label={g('framesPerSecond')} options={[60, 30].map((n) => ({ value: n, label: g('fps', { x: n }) }))} value={s.fps === 30 ? 30 : 60} onpick={(fps) => save({ fps })} /></div>
          <div class="line">
            {@render line(g('bitrate'), g(s.bitrate_kbps == null ? 'followsTheResolution' : 'setByHand'))}
            <span class="rate"><Button size="small" aria-pressed={s.bitrate_kbps == null} onclick={() => save({ bitrate_kbps: null })}>{g('auto')}</Button>{@render slider('mbps', g('bitrate'), shown('mbps', mbps), 2, 100, 1, g('mbitS', { x: shown('mbps', mbps) }), (v) => save({ bitrate_kbps: v * 1000 }))}</span>
          </div>
          <div class="line">{@render line(g('videoFormat'), formatHelp)}{#if ps4}<b class="mono">H.264</b>{:else}<Choice label={g('videoFormat')} options={[{ value: 'auto', label: g('auto') }, { value: 'h264', label: 'H.264' }, { value: 'h265', label: 'H.265' }] as { value: PsSettings['codec']; label: string }[]} value={s.codec} onpick={(codec) => save({ codec })} />{/if}</div>
          <div class="line">{@render line(g('openTheGameInFull'), '')}<Toggle label={g('openTheGameInFull')} on={s.fullscreen} onchange={(fullscreen) => save({ fullscreen })} /></div>
        {:else if rubric === 'keys'}
          <div class="keys">
            <div class="drawing">
              <PadDrawing {aim} onaim={reveal} />
              <p role="status">{#if waiting}<b>{g('pressAKeyOrClick')}</b> {g('escCancelsBackspaceRemovesThe')}{:else}{moved || g('clickAKeyToChange')}{/if}</p>
              <Button kind="bare" size="small" icon="update" onclick={byDefault}>{g('defaultLayout')}</Button>
            </div>
            <!-- svelte-ignore a11y_no_static_element_interactions -->
            <div class="list" bind:this={list} onpointerover={(e) => !waiting && (aim = (e.target as Element).closest<HTMLElement>('[data-k]')?.dataset.k ?? aim)} onfocusin={(e) => !waiting && (aim = (e.target as Element).closest<HTMLElement>('[data-k]')?.dataset.k ?? aim)}>
              {#each GROUPS as actions, n (n)}
                <h3>{tx('games', `keyGroup.${n}`)}</h3>
                <ul>
                  {#each actions as a (a)}
                    {@const inputs = psInputsOf(l, a)}
                    <li data-k={a} class:aimed={aim === a}>
                      <span>{actionName(a)}</span>
                      <span class="caps">
                        {#each inputs as i, k (k)}<button type="button" class="cap" class:hears={waitsFor(a, i)} aria-label={g('change', { x: actionName(a), t: nameOf(i) })} onclick={() => listenFor(a, i)}>{waitsFor(a, i) ? '…' : nameOf(i)}</button>{/each}
                        {#if !inputs.length}<button type="button" class="cap none" class:hears={waitsFor(a, null)} aria-label={g('change', { x: actionName(a), t: g('none') })} onclick={() => listenFor(a, null)}>{waitsFor(a, null) ? '…' : g('none')}</button>
                        {:else}<button type="button" class="cap plus" class:hears={waitsFor(a, null)} aria-label={g('addAKey', { x: actionName(a) })} onclick={() => listenFor(a, null)}>{waitsFor(a, null) ? '…' : '+'}</button>{/if}
                      </span>
                    </li>
                  {/each}
                </ul>
              {/each}
              <h3>{g('mouse')}</h3>
              <div class="line switch">{@render line(g('theMouseHoldsTheRight'), g('toAimAndTurnThe'))}<Toggle label={g('theMouseHoldsTheRight')} on={l.mouse_stick} onchange={(mouse_stick) => saveLayout({ ...l, mouse_stick })} /></div>
              <Fold open={l.mouse_stick}>
                <div class="line">{@render line(g('sensitivity'), '')}{@render slider('sens', g('sensitivity'), shown('sens', l.sensitivity), 0.2, 5, 0.1, ms(shown('sens', l.sensitivity), 1), (v) => saveLayout({ ...l, sensitivity: Math.round(v * 10) / 10 }))}</div>
                <div class="line">{@render line(g('startingResponse'), '')}<Choice label={g('startingResponse')} options={[0, 1, 2].map((value) => ({ value, label: g(`react.${value}`) }))} value={curve} onpick={(v) => saveLayout({ ...l, curve: psCurves[v] })} /></div>
                <div class="line">{@render line(g('minimumTilt'), g('toGetPastGamesDead'))}{@render slider('dead', g('minimumTilt'), shown('dead', l.deadzone * 100), 0, 50, 1, percent(shown('dead', l.deadzone * 100)), (v) => saveLayout({ ...l, deadzone: v / 100 }))}</div>
                <div class="line switch">{@render line(g('invertVerticalAxis'), '')}<Toggle label={g('invertVerticalAxis')} on={l.invert_y} onchange={(invert_y) => saveLayout({ ...l, invert_y })} /></div>
              </Fold>
            </div>
          </div>
        {:else}
          <div class="big"><PadDrawing /></div>
          {#each [['rumble', 'rumble'], ['triggers', 'adaptiveTriggers']] as const as [key, title] (key)}
            <div class="line">{@render line(g(title), '')}{@render slider(key, g(title), shown(key, s[key]), 0, 100, 10, percent(shown(key, s[key])), (v) => save({ [key]: v }))}</div>
          {/each}
        {/if}
      {/if}
    </div>
  </main>
</div>

<style>
  .ps-settings {
    position: fixed;
    inset: 0;
    z-index: 5;
    display: grid;
    grid-template-columns: 268px 1fr;
    padding-top: 40px;
    background: var(--kn-background);
    color: var(--kn-text);
    /* Les mêmes contrastes que sur l'accueil d'une console. */
    --kn-muted: #3e4b55;
    --kn-line-strong: rgb(11 17 23 / 0.26);
    --kn-line: rgb(11 17 23 / 0.16);
  }
  .ps-settings[data-theme='dark'] {
    --kn-muted: #c2ced3;
    --kn-line-strong: rgb(227 237 240 / 0.3);
    --kn-line: rgb(227 237 240 / 0.16);
  }
  nav {
    padding: 16px 14px 0 26px;
    border-right: 1px solid var(--kn-line);
    overflow-y: auto;
  }
  .back {
    display: block;
    margin-left: -8px;
  }
  .who {
    padding: 14px 0 24px 8px;
  }
  .stele {
    display: grid;
    font-size: 104px;
    line-height: 1;
  }
  .stele.off {
    filter: grayscale(1) brightness(0.6);
  }
  h1 {
    font-size: 25px;
    margin: 22px 0 4px;
    overflow-wrap: anywhere;
  }
  .who p {
    display: flex;
    align-items: center;
    gap: 8px;
    color: var(--kn-muted);
  }
  .rubric {
    display: flex;
    align-items: center;
    gap: 12px;
    width: 100%;
    min-height: 46px;
    padding: 0 14px;
    border-radius: 9px;
    font-weight: 550;
    color: var(--kn-text-second);
    text-align: left;
    transition: background 0.2s;
  }
  .rubric:hover {
    background: color-mix(in srgb, var(--kn-text) 6%, transparent);
  }
  .rubric[aria-current] {
    background: var(--kn-surface);
    color: var(--kn-text);
    box-shadow:
      inset 0 0 0 1px var(--kn-line),
      inset 3px 0 0 var(--kn-accent);
  }
  .rubric :global(.kn-pic) {
    color: var(--kn-muted);
  }
  main {
    overflow: auto;
    padding: 26px 44px 50px;
    outline: none;
    scrollbar-width: thin;
  }
  .page {
    position: relative;
    max-width: 900px;
  }
  h2 {
    font-size: 30px;
  }
  .lead {
    margin: 8px 0 18px;
    color: var(--kn-muted);
  }
  .error {
    margin-bottom: 14px;
    color: var(--kn-bad);
  }
  h3 {
    font-size: 16px;
    font-weight: 620;
    font-stretch: 100%;
    letter-spacing: 0;
    margin: 26px 0 4px;
  }
  .line {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    align-items: center;
    gap: 6px 30px;
    min-height: 66px;
    padding: 10px 0;
    border-top: 1px solid var(--kn-line);
  }
  .line b {
    font-weight: 600;
  }
  .line p {
    max-width: 58ch;
    margin-top: 2px;
    font-size: 15px;
    line-height: 1.35;
    color: var(--kn-muted);
  }
  .mono,
  output {
    font-family: var(--kn-font-mono);
    font-size: 0.86em;
    letter-spacing: -0.02em;
  }
  .slide,
  .rate {
    display: flex;
    align-items: center;
    gap: 16px;
  }
  .rate :global([aria-pressed='true']) {
    background: var(--kn-surface);
    box-shadow: inset 0 0 0 1.5px var(--kn-accent);
  }
  input[type='range'] {
    appearance: none;
    width: 230px;
    height: 44px;
    margin: 0;
    background: none;
    cursor: pointer;
  }
  input::-webkit-slider-runnable-track {
    height: 4px;
    border-radius: 2px;
    background: linear-gradient(90deg, var(--kn-accent) var(--p), var(--kn-line-strong) var(--p));
  }
  input::-webkit-slider-thumb {
    appearance: none;
    width: 18px;
    height: 22px;
    margin-top: -9px;
    border-radius: 4px;
    background: var(--kn-text);
  }
  output {
    min-width: 92px;
    text-align: right;
  }
  .keys {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 392px;
    gap: 34px;
    height: 560px;
    margin-top: 4px;
  }
  .drawing {
    align-self: center;
    text-align: center;
  }
  .drawing p {
    min-height: 46px;
    margin: 6px 0 4px;
    font-size: 15px;
    color: var(--kn-muted);
  }
  .drawing p b {
    display: block;
    color: var(--kn-accent);
  }
  .list {
    position: relative;
    overflow: auto;
    scrollbar-width: thin;
    padding-right: 14px;
  }
  .list h3 {
    position: sticky;
    top: 0;
    z-index: 1;
    margin: 0;
    padding: 10px 0 6px;
    background: var(--kn-background);
  }
  .list li {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    min-height: 52px;
    padding: 4px 10px;
    margin: 0 -10px;
    border-radius: 9px;
    font-size: 15.5px;
  }
  .aimed {
    background: color-mix(in srgb, var(--kn-accent) 11%, transparent);
  }
  .caps {
    display: flex;
    flex: none;
    gap: 5px;
  }
  .ps-settings :global(.choice button) {
    padding: 0 13px;
  }
  .cap {
    min-width: 44px;
    min-height: 44px;
    padding: 0 12px;
    border-radius: 8px;
    font-size: 14.5px;
    font-weight: 600;
    text-align: center;
    white-space: nowrap;
    background: var(--kn-surface);
    box-shadow:
      inset 0 0 0 1px var(--kn-line-strong),
      inset 0 -3px 0 var(--kn-line);
  }
  .cap:hover {
    box-shadow: inset 0 0 0 1.5px var(--kn-accent);
  }
  .none {
    color: var(--kn-muted);
    font-weight: 450;
  }
  .plus {
    text-align: center;
    padding: 0;
    font-size: 19px;
    color: var(--kn-muted);
    background: none;
    box-shadow: none;
  }
  .hears {
    background: var(--kn-fill);
    color: var(--kn-on-fill);
    box-shadow: none;
    animation: beat 1s ease-in-out infinite alternate;
  }
  @keyframes beat {
    to {
      opacity: 0.6;
    }
  }
  .list .line {
    grid-template-columns: 1fr;
    gap: 8px;
  }
  .list .line.switch {
    grid-template-columns: 1fr auto;
  }
  .list .slide input {
    flex: 1;
    width: auto;
    min-width: 0;
  }
  .list :global(.fold .line) {
    padding-left: 20px;
  }
  .big {
    display: grid;
    place-items: center;
    height: 300px;
  }
  .big :global(svg) {
    width: 430px;
  }
  .accounts li {
    display: flex;
    align-items: center;
    gap: 12px;
    min-height: 52px;
    border-top: 1px solid var(--kn-line);
  }
  .accounts :global(.kn-pic) {
    color: var(--kn-muted);
  }
  .more {
    display: block;
    margin-top: 8px;
  }
  .end {
    margin: 26px 0 0 -12px;
  }
  .danger :global(.kn-bt) {
    color: var(--kn-bad);
  }
  .sure {
    margin-left: 12px;
    padding: 20px 22px;
    border-radius: 14px;
    box-shadow: inset 0 0 0 1px var(--kn-bad);
  }
  .acts {
    display: flex;
    gap: 10px;
    margin-top: 14px;
  }
  @media (max-width: 1000px) {
    .keys {
      grid-template-columns: 1fr;
      height: auto;
    }
    .drawing {
      display: none;
    }
    .list {
      overflow: visible;
    }
  }
  @media (max-width: 760px) {
    .ps-settings {
      grid-template-columns: 200px 1fr;
    }
    main {
      padding: 20px 20px 40px;
    }
    .line {
      grid-template-columns: 1fr;
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .hears {
      animation: none;
    }
  }
  @media (forced-colors: active) {
    .rubric[aria-current] {
      outline: 2px solid Highlight;
      outline-offset: -2px;
    }
    .cap {
      border: 1px solid ButtonText;
    }
    input::-webkit-slider-runnable-track {
      forced-color-adjust: none;
      height: 8px;
      border: 1px solid CanvasText;
      background: linear-gradient(90deg, Highlight var(--p), Canvas var(--p));
    }
    input::-webkit-slider-thumb {
      forced-color-adjust: none;
      margin-top: -8px;
      border: 2px solid Canvas;
      background: ButtonText;
    }
  }
</style>

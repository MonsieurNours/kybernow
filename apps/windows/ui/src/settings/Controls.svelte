<!-- « Commandes » : ce que le clavier, la souris, le stylet et la manette font sur l'ordinateur. -->
<script lang="ts">
  import { Choice, Icon } from '$cristal'
  import { tx } from '$cristal/texts'
  import { available } from '../cristal/available.svelte'
  import { t } from '../lib/i18n/index.svelte'
  import MenuModes from './MenuModes.svelte'
  import type { Room } from './model.svelte'
  import { page } from './page.svelte'
  import Row from './Row.svelte'
  import Scene from './Scene.svelte'

  let { room }: { room: Room } = $props()
  const T = page.text
  const MICE = ['auto', 'bureau', 'jeu'] as const
  const WHEN = ['fullscreen', 'always', 'never'] as const
  // Manette : « Auto » garde la vraie (DualSense), « Xbox » la présente toujours comme une Xbox 360.
  const xbox = $derived(room.s.gamepad === 'xbox360')
  const values = $derived({ souris: MICE.indexOf(room.s.mouse), stylet: room.s.pen === 'mouse' ? 1 : 0, immersif: WHEN.indexOf(room.s.immersive ?? 'fullscreen'), manette: xbox ? 2 : available.realDualSense && room.drawn.pad === 'dualsense' ? 1 : 0 })
  const receives = $derived({
    souris: [0, 1, 2].map((i) => T(`scene.recus.souris.${i}`)),
    stylet: [0, 1].map((i) => T(`scene.recus.stylet.${i}`)),
    immersif: [T('scene.recus.immersif.0'), T('scene.recus.immersif.1'), page.mock ? T('scene.recus.immersif.2') : t('settings.immersive_never_gets')],
    manette: [0, 1, 2].map((i) => T(`scene.recus.manette.${i}`)),
  })
  /** Ce que les jeux voient : 2 oui, 1 pas encore, 0 non. */
  const uses = $derived(xbox ? [2, 2, 0, 0, 0, 0] : available.realDualSense ? [2, 2, 2, 2, 2, 1] : [2, 2, 2, 2, 1, 1])
</script>

<Scene kind="commandes" name={room.computer.name} here={String(page.names.moi)} v={values} x={{ s: { recus: receives } }} />
<ul class="rg-ls">
  <Row id="menu" large><MenuModes button={room.s.menu === 'button'} picture={room.computer.preview} onpick={(b) => room.save({ menu: b ? 'button' : 'bar' })} /></Row>
  <Row id="souris"><Choice label={T('setting.souris.label')} options={MICE.map((value, i) => ({ value, label: T(`value.souris.${i}`) }))} value={room.s.mouse} onpick={(mouse) => room.save({ mouse })} /></Row>
  <Row id="stylet"><Choice label={T('setting.stylet.label')} options={(['pressure', 'mouse'] as const).map((value, i) => ({ value, label: T(`value.stylet.${i}`) }))} value={room.s.pen === 'mouse' ? 'mouse' : 'pressure'} onpick={(pen) => room.save({ pen })} /></Row>
  <Row id="immersif" large help={page.mock ? undefined : t('settings.immersive_help')}>
    <Choice label={T('setting.immersif.label')} options={WHEN.map((value, i) => ({ value, label: T(`value.immersif.${i}`) }))} value={room.s.immersive ?? 'fullscreen'} onpick={(immersive) => room.save({ immersive })} />
  </Row>
  {#if page.mock && !room.mac}<Row id="cmd" on={true} onchange={() => {}} />{/if}
  {#if room.mac}<Row id="cmd" title={t('settings.ctrl_command')} help={t('settings.ctrl_command_help')} on={room.s.ctrl_command ?? true} onchange={(ctrl_command) => room.save({ ctrl_command })} />{/if}
  <Row id="manette">
    <Choice label={T('setting.manette.label')} options={[{ value: 'fidele' as const, label: T('value.manette.0') }, ...(available.realDualSense ? [{ value: 'dualsense' as const, label: T('value.manette.1') }] : []), { value: 'xbox360' as const, label: T('value.manette.2') }]} value={available.realDualSense && room.drawn.pad === 'dualsense' ? 'dualsense' : room.s.gamepad} onpick={(v) => ((room.drawn.pad = v), v !== 'dualsense' && room.save({ gamepad: v }))} />
    {#snippet more()}
      <div class="rg-marche">
        <h5>{T('gamepadView.titre')}</h5>
        <ul>
          {#each uses as u, i (i)}<li class="e{u}"><Icon name={u === 2 ? 'ok' : u ? 'horloge' : 'non'} /><span>{T(`gamepadView.rows.${i}`)}</span><small>{T(`gamepadView.${u === 2 ? 'oui' : u ? 'pas' : 'non'}`)}</small></li>{/each}
        </ul>
        <p class="rg-nb">{T('gamepadView.triche')}</p>
      </div>
    {/snippet}
  </Row>
  <Row id="presse" on={room.s.clipboard} onchange={(clipboard) => room.save({ clipboard })} />
</ul>

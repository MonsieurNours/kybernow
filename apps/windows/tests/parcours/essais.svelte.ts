// Pose un composant de l'app dans la page d'essai, avec des propriétés que l'essai change ensuite.
import { mount, unmount, type Component } from 'svelte'
import '../../../../brand/v3/produits/web/kybernow.css'
import '../../ui/src/app.css'
import '$cristal/cristal.css'
import { setAppearance } from '$cristal'
import { load, tx } from '$cristal/texts'
import { answerBy, noticeBy } from '../../ui/src/lib/arrivals'
import * as pads from '../../ui/src/lib/pads'
import { Sounds } from '../../ui/src/lib/sounds'
import { Opening } from '../../ui/src/cristal/opening.svelte'
import { Room } from '../../ui/src/settings/model.svelte'
import { upscaleShown } from '../../ui/src/session/upscale'
import { Settled } from '../../ui/src/journey/settled'
import { loans } from '../../ui/src/cristal/loans.svelte'
import Add from '../../ui/src/journey/Add.svelte'
import Join from '../../ui/src/journey/Join.svelte'
import LendAsk from '../../ui/src/journey/LendAsk.svelte'
import NearAsk from '../../ui/src/journey/NearAsk.svelte'
import UseAsDisplay from '../../ui/src/journey/UseAsDisplay.svelte'
import AsDisplay from '../../ui/src/session/AsDisplay.svelte'
import Pair from '../../ui/src/console/Pair.svelte'
import Settings from '../../ui/src/console/Settings.svelte'
import Shelf from '../../ui/src/console/Shelf.svelte'
import Gamepads from '../../ui/src/settings/Gamepads.svelte'
import LendCode from '../../ui/src/settings/LendCode.svelte'
import HomeScreen from '../../ui/src/cristal/HomeScreen.svelte'
import TitleRow from '../../ui/src/cristal/TitleRow.svelte'
import SessionComputer from '$cristal/session/Computer.svelte'
import { Desk } from '../../ui/src/session/desk.svelte'
import Palette from '../../ui/src/settings/Palette.svelte'
import { StationSettings } from '../../ui/src/settings/station.svelte'

const all = { Add, Join, LendAsk, Pair, Settings, Shelf, LendCode, HomeScreen, TitleRow, Gamepads, NearAsk, UseAsDisplay, AsDisplay, Palette, SessionComputer } as unknown as Record<string, Component>
setAppearance('dark')
await load(['link', 'settings', 'games', 'session'], 'fr')
const target = document.getElementById('app')!
target.className = 'kn'
target.dataset.theme = 'dark'
target.style.cssText = 'position:fixed;inset:0;--left:0;--top:0'
let shown: object | null = null
Object.assign(window, {
  essai: {
    pose(name: string, given: Record<string, unknown>) {
      if (shown) void unmount(shown)
      const props = $state(given)
      shown = mount(all[name], { target, props })
      return props
    },
    retire: () => (shown && void unmount(shown), (shown = null)),
    answerBy,
    noticeBy,
    loans,
    StationSettings,
    reglage: (id: string) => tx('settings', `setting.${id}.label`),
    Sounds,
    desk: () => {
      let made!: Desk
      $effect.root(() => void (made = new Desk()))
      return made
    },
    pads,
    Opening,
    Settled,
    Room,
    upscaleShown,
  },
})

<!-- Tous les composants, dans les deux thèmes et les deux teintes : pour les regarder et les éprouver au clavier. Développement seulement. -->
<script lang="ts">
  import { Block } from './block'
  import { BlockThumb } from './thumb'
  import { Button, Choice, CodeTiles, Dot, Expand, Field, Icon, Logo, Mark, MenuItem, Notice, setAppearance, Surface, theme, Toggle, type IconName, type NoticeText, type Tint } from './index'
  import { ICONS } from '../../brand/v3/produits/web/symboles.js'

  let tint = $state<Tint>('spectre')
  let profile = $state('jeu')
  let on = $state(true)
  let more = $state(false)
  let menu = $state(false)
  let dialog = $state(false)
  let alive = $state(true)
  let notice = $state<NoticeText | null>(null)
  let name = $state('')
  let menuButton: HTMLButtonElement | null = $state(null)
  let dialogButton: HTMLButtonElement | null = $state(null)
</script>

<main class="kn" data-tint={tint}>
  <header>
    <Logo {tint} />
    <Choice label="Thème" options={[{ value: 'light', label: 'Clair' }, { value: 'dark', label: 'Sombre' }, { value: 'system', label: 'Système' }]} value={theme.appearance} onpick={setAppearance} />
    <Choice label="Teinte" options={[{ value: 'spectre', label: 'Spectre' }, { value: 'glacier', label: 'Glacier' }]} value={tint} onpick={(t) => (tint = t)} />
  </header>

  <section>
    <h2>Boutons</h2>
    <p class="row"><Button kind="primary" size="large">Se connecter</Button><Button size="large">Votre ordinateur</Button><Button>Annuler</Button><Button kind="bare" icon="plus">Ajouter</Button><Button size="small" end="suite">Tout voir</Button><Button disabled>Impossible</Button><Button href="#haut" end="suite">Un lien</Button></p>
  </section>

  <section>
    <h2>Choix</h2>
    <p class="row">
      <Choice label="Profil" options={[{ value: 'jeu', label: 'Jeu' }, { value: 'bureau', label: 'Bureau' }, { value: 'max', label: 'Max' }, { value: 'auto', label: 'Auto', why: 'pas de test' }]} value={profile} onpick={(p) => (profile = p)} />
      <Toggle label="Interrupteur" {on} onchange={(v) => (on = v)} /><Toggle label="Refusé" on={false} onchange={() => {}} disabled />
      <Dot /><Dot state="waiting" /><Dot state="off" /><Dot state="alert" />
    </p>
    <p class="row"><Field label="Nom" placeholder="PC du bureau" bind:value={name} /><Field label="Code" value="42" error="Ce code n’existe pas." /><CodeTiles code="482 913" /></p>
    <p class="row"><Field label="Écran" options={[{ value: 'a', label: 'Le plus grand' }, { value: 'b', label: 'Tous' }]} value="a" help="Celui de cet appareil." /><Field label="Message" rows={3} /></p>
  </section>

  <section>
    <h2>Mouvement</h2>
    <p class="row">
      <Button bind:el={menuButton} aria-expanded={menu} onclick={() => (menu = !menu)}>Menu</Button>
      <Button bind:el={dialogButton} onclick={() => (dialog = true)}>Dialogue</Button>
      <Button onclick={() => (notice = { text: 'C’est noté' })}>Avis</Button>
      <Button aria-expanded={more} onclick={() => (more = !more)}>Déplier</Button>
      <Button onclick={() => (alive = !alive)}>{alive ? 'Éteindre' : 'Rallumer'}</Button>
    </p>
    <Expand open={more}><p>Un détail, sous sa ligne.</p></Expand>
  </section>

  <section class="stage"><Block place={{ x: 160, y: 150, side: 220 }} {tint} dark={theme.now === 'dark'} life={alive ? 1 : 0} picture={null} /></section>
  <section class="row thumbs"><BlockThumb {tint} /><BlockThumb off /><BlockThumb tint="rubis" /><Mark {tint} /><Mark product="station" {tint} /><Mark product="share" {tint} /><Mark product="admin" {tint} /></section>
  <section class="icons">{#each Object.keys(ICONS) as i (i)}<span title={i}><Icon name={i as IconName} /></span>{/each}</section>

  <Surface open={menu} onclose={() => (menu = false)} role="menu" label="Menu" veil={false} place="menu" from={() => menuButton} style="width:300px">
    <MenuItem icon="plus" label="Ajouter" onpick={() => (menu = false)} /><MenuItem icon="code" label="Rejoindre" onpick={() => (menu = false)} /> <MenuItem icon="ecran" label="Plein écran" checked={on} onpick={() => (on = !on)} /><MenuItem icon="corbeille" label="Retirer" danger onpick={() => (menu = false)} />
  </Surface>
  <Surface open={dialog} onclose={() => (dialog = false)} labelledby="planche-q" describedby="planche-t" place="dialog" from={() => dialogButton}>
    <h2 id="planche-q">Une question</h2>
    <p id="planche-t">Un texte court.</p>
    <p class="row"><Button kind="primary" size="large" onclick={() => (dialog = false)}>D’accord</Button><Button size="large" onclick={() => (dialog = false)}>Annuler</Button></p>
  </Surface>
  <!-- `?fige` (fidelite.mjs) : l'avis reste, pour être mesuré. -->
  <Notice {notice} ms={location.search.includes('fige') ? 600_000 : undefined} onend={() => (notice = null)} />
</main>

<style>
  main {
    position: relative;
    min-height: 100vh;
    padding: 30px 40px 60px;
  }
  header,
  .row {
    display: flex;
    align-items: center;
    gap: 16px;
    flex-wrap: wrap;
  }
  section {
    margin-top: 28px;
  }
  h2 {
    font-size: 20px;
    margin-bottom: 12px;
  }
  .stage {
    position: relative;
    height: 300px;
  }
  .thumbs {
    font-size: 64px;
  }
  .icons {
    display: flex;
    flex-wrap: wrap;
    gap: 14px;
    font-size: 20px;
  }
</style>

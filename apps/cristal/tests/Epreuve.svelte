<!-- Les cas difficiles des composants, pour comportement.mjs : page longue, focus perdu, thèmes imbriqués, 320 points. Développement seulement. -->
<script lang="ts">
  import { Button, Choice, Dot, Field, Logo, MenuItem, Notice, Rich, Surface, Toggle, type NoticeText } from '../index'
  import { Block } from '../block'
  import { BlockThumb } from '../thumb'
  import { load, tx } from '../texts'
  import { fill } from '../lib/format'

  let menu = $state(false)
  let dialog = $state(false)
  let inner = $state(false)
  let elsewhere = $state(false)
  let busy = $state(false)
  let long = $state(false)
  let sheet = $state(false)
  let notice = $state<NoticeText | null>(null)
  let profile = $state('jeu')
  let checked = $state(true)
  let menuButton: HTMLButtonElement | null = $state(null)
  let dialogButton: HTMLButtonElement | null = $state(null)
  let page: HTMLElement | null = $state(null)

  Object.assign(window, { epreuve: { say: (text: string | null) => (notice = text ? { text } : null), load, tx, close: () => (dialog = false) } })
</script>

<main class="kn" data-tint="spectre" bind:this={page}>
  <div class="stage"><Block place={{ x: 60, y: 60, side: 100 }} tint="spectre" dark life={1} picture={null} follow={page} /></div>
  <div class="far"></div>
  <p class="row">
    <Button id="b-menu" bind:el={menuButton} aria-expanded={menu} onclick={() => (menu = !menu)}>Menu</Button>
    <Button id="b-dialog" bind:el={dialogButton} onclick={() => (dialog = true)}>Dialogue</Button>
    <Button id="b-sheet" onclick={() => (sheet = true)}>Feuille</Button>
    <Button id="b-after">Après</Button>
    <Button id="b-link" href="#ici">Lien</Button>
  </p>
  <Choice label="Profil" options={[{ value: 'jeu', label: 'Jeu' }, { value: 'auto', label: 'Auto', why: 'pas encore de test' }, { value: 'max', label: 'Max' }]} value={profile} onpick={(v) => (profile = v)} />
  <p id="raison">Réservé au propriétaire</p>
  <Choice label="Refusé" describedby="raison" disabled options={[{ value: 'a', label: 'Oui' }, { value: 'b', label: 'Non' }]} value="b" onpick={() => (profile = 'faute')} />
  <Choice label="Long" options={['Ordinateur portable', 'Télévision du salon', 'Écran supplémentaire', 'Anticonstitutionnellement'].map((l) => ({ value: l, label: l }))} value="Ordinateur portable" onpick={() => {}} />
  <p><Button size="large" kind="primary">Reprendre là où vous en étiez sur votre ordinateur</Button></p>
  <span id="dit-ailleurs">Dit ailleurs</span>
  <Field label="Nom" help="Vu par vos invités." error="Trop court." aria-describedby="dit-ailleurs" />
  <Field label="Écran" options={[{ value: 'a', label: 'Le plus grand' }, { value: 'b', label: 'Tous' }]} value="b" />
  <Field label="Message" rows={3} />
  <p id="riche"><Rich text={fill('Sur *{n}*, {n}', { n: 'A*B' }, true)} /></p>
  <div class="themes">
    <div data-theme="dark" data-tint="glacier" id="nuit"><BlockThumb tint="glacier" /><Dot /><div data-theme="light" id="jour"><BlockThumb tint="glacier" /></div></div>
    <div id="rubis" data-tint="rubis"><BlockThumb tint="rubis" /><BlockThumb tint="rubis" off /><Button kind="primary">Rubis</Button></div>
    <Logo />
  </div>
  <Toggle label="Un" on={checked} onchange={(v) => (checked = v)} />
  <div class="far"></div>

  <Surface open={menu} onclose={() => (menu = false)} role="menu" label="Menu" veil={false} place="menu" from={() => menuButton} style="width:240px">
    <MenuItem icon="plus" label="Ajouter" onpick={() => (menu = false)} />
    <MenuItem label="Coché" {checked} onpick={() => (checked = !checked)} />
    <MenuItem label="Un seul" checked={false} one onpick={() => {}} />
  </Surface>
  <Surface open={dialog} onclose={() => (dialog = false)} labelledby="t-dialogue" describedby="p-dialogue" place="dialog" from={() => dialogButton}>
    <h2 id="t-dialogue">Une question</h2>
    <p id="p-dialogue">Un texte.</p>
    <Button id="d-un" disabled={busy} onclick={() => (busy = true)}>Envoyer</Button>
    <button type="button" tabindex="-1" id="d-hors">Hors tabulation</button>
    <select id="d-liste"><option>Un</option></select>
    <textarea id="d-texte"></textarea>
    <details id="d-details"><summary id="d-dernier">Détail</summary>…</details>
    <Button id="d-long" onclick={() => (long = !long)}>Allonger</Button>
    <Button id="d-dedans" onclick={() => (inner = true)}>Encore</Button>
    <Button id="d-ailleurs" onclick={() => (elsewhere = true)}>Ailleurs</Button>
    <select id="d-fin"><option>Un</option></select>
    {#if long}<div style:height="3000px"></div>{/if}
    <Surface open={inner} onclose={() => (inner = false)} label="Dedans" place="dialog"><Button id="i-un">Un</Button></Surface>
  </Surface>
  <!-- Ouverte depuis le dialogue, posée dans une autre partie de la page. -->
  <section>
    <Button id="b-voisin">Voisin</Button>
    <Surface open={elsewhere} onclose={() => (elsewhere = false)} label="Ailleurs" place="dialog"><Button id="a-un">Un</Button></Surface>
  </section>
  <Surface open={sheet} onclose={() => (sheet = false)} label="Feuille" place="sheet"><Button id="s-un" onclick={() => (sheet = false)}>Fermer</Button></Surface>
  <Notice {notice} onend={() => (notice = null)} />
</main>

<style>
  main {
    padding: 16px;
  }
  .far {
    height: 1600px;
  }
  .stage {
    position: relative;
    height: 120px;
  }
  .row {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }
  .themes {
    font-size: 40px;
  }
</style>

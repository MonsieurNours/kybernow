<!--
  Barre de titre dessinée par l'app (fenêtre sans cadre), boutons de Windows 11 à droite. Le bouton du compte, sur
  l'accueil, à côté de « Réglages de l'app » (docs/link-ui.md « Accueil et compte KyberNow ») : sans compte KyberNow,
  « Connecter un compte » (icône d'une personne) ; « Connexion au compte… » pendant la connexion. Avec un compte
  (docs/relais-prive-et-sso.md, 4) : le nom du compte, et son menu « Changer de compte », « Gérer le compte »,
  « Se déconnecter » (confirmé dans le menu, mêmes textes que les réglages de l'app) ; avec plusieurs comptes, une
  rubrique par compte (son nom, puis les trois actions).
-->
<script lang="ts">
  import Mark from './lib/Mark.svelte'
  import Icon from './lib/Icon.svelte'
  import type { AccountView } from './lib/api'
  import { currentWindow } from './lib/api'
  import { t } from './lib/i18n/index.svelte'
  import { menuKeys } from './lib/menukeys'

  let {
    title = 'KyberNow Link',
    onback,
    onapp,
    badge = false,
    onaccount,
    signInLabel = null,
    signingIn = false,
    crowded = false,
    accounts = [],
    accountMenu = $bindable(null),
    signingOut = null,
    onswitch,
    onmanage,
    onsignout,
  }: {
    title?: string
    onback?: () => void
    onapp?: () => void
    badge?: boolean
    onaccount?: () => void
    /** « Se connecter à {relais} » (« Dernier relais ») ; `null` : « Connecter un compte ». */
    signInLabel?: string | null
    signingIn?: boolean
    /** L'avis de la mise à jour occupe le milieu de la barre : dans une fenêtre étroite, l'icône seule. */
    crowded?: boolean
    /** Les comptes connectés, quand le bouton du compte se montre avec eux (vide : « Connecter un compte », ou rien). */
    accounts?: AccountView[]
    /** Le menu du bouton du compte, ouvert ; `confirm` : la déconnexion de ce compte à confirmer. */
    accountMenu?: { confirm: string | null } | null
    /** Une déconnexion en cours (le relais a 8 s pour répondre). */
    signingOut?: string | null
    onswitch?: (key: string) => void
    onmanage?: (key: string) => void
    onsignout?: (key: string) => void
  } = $props()

  /** Le nom du compte ; avec plusieurs comptes, leurs noms. */
  const accountLabel = $derived(accounts.map((a) => a.name).join(' · '))
  const closeMenu = () => (accountMenu = null)
  /** Une action choisie : le menu se ferme d'abord. */
  const pick = (f: ((key: string) => void) | undefined, key: string) => {
    accountMenu = null
    f?.(key)
  }
</script>

<svelte:window onpointerdown={(e) => accountMenu && !(e.target as Element).closest('.account-anchor') && (accountMenu = null)} />

<header data-tauri-drag-region data-stays-active>
  <div class="left" data-tauri-drag-region>
    {#if onback}
      <button class="back" aria-label={t('titlebar.back')} onclick={onback}><Icon name="back" size={16} /></button>
    {/if}
    <Mark size={16} state="now" />
    <span data-tauri-drag-region>{title}</span>
  </div>
  <div class="caption">
    {#if accounts.length > 0}
      <div class="anchor account-anchor">
        <button
          class="account named"
          class:crowded
          aria-haspopup="menu"
          aria-expanded={accountMenu !== null}
          aria-label={signingIn ? t('account.signing_in') : t('account.button', { name: accountLabel })}
          onclick={() => (accountMenu = accountMenu ? null : { confirm: null })}
          ><Icon name="user" size={15} stroke={2} /><span class="label">{signingIn ? t('account.signing_in') : accountLabel}</span><span class="caret"><Icon name="caret" size={13} stroke={2} /></span></button
        >
        {#if accountMenu}
          <div class="menu" role="menu" use:menuKeys={closeMenu} aria-label={t('account.button', { name: accountLabel })}>
            {#each accounts as a, i (a.key)}
              {#if i > 0}<div class="sep" role="separator"></div>{/if}
              {#if accounts.length > 1}<div class="title" aria-hidden="true">{a.name}</div>{/if}
              {#if accountMenu.confirm === a.key}
                <!-- La confirmation de « Se déconnecter », comme dans les réglages de l'app. -->
                <p class="confirm">{t('account.sign_out_confirm', { account: a.name })}</p>
                <button role="menuitem" class="danger" onclick={() => pick(onsignout, a.key)}>{t('account.sign_out')}</button>
                <button role="menuitem" onclick={() => accountMenu && (accountMenu.confirm = null)}>{t('common.cancel')}</button>
              {:else}
                <button role="menuitem" disabled={signingIn || signingOut === a.key} onclick={() => pick(onswitch, a.key)}>{t('account.switch')}</button>
                <button role="menuitem" onclick={() => pick(onmanage, a.key)}>{t('account.manage')}</button>
                <button role="menuitem" disabled={signingOut === a.key} onclick={() => accountMenu && (accountMenu.confirm = a.key)}>{t('account.sign_out')}</button>
              {/if}
            {/each}
          </div>
        {/if}
      </div>
    {:else if onaccount}
      <button
        class="account"
        class:crowded
        disabled={signingIn}
        aria-label={signingIn ? t('account.signing_in') : (signInLabel ?? t('account.sign_in'))}
        title={signingIn ? undefined : (signInLabel ?? undefined)}
        onclick={onaccount}
        ><Icon name="user" size={15} stroke={2} /><span class="label">{signingIn ? t('account.signing_in') : (signInLabel ?? t('account.sign_in'))}</span></button
      >
    {/if}
    {#if onapp}
      <button aria-label={t('titlebar.app_settings')} class="gear" onclick={onapp}><Icon name="gear" size={16} stroke={1.6} />{#if badge}<span class="badge"></span>{/if}</button>
    {/if}
    <button aria-label={t('titlebar.minimize')} onclick={() => currentWindow().minimize()}><Icon name="minimize" size={12} stroke={1.2} /></button>
    <button aria-label={t('titlebar.maximize')} onclick={() => currentWindow().toggleMaximize()}><Icon name="maximize" size={11} stroke={1.2} /></button>
    <button aria-label={t('common.close')} class="close" onclick={() => currentWindow().close()}><Icon name="x" size={12} stroke={1.2} /></button>
  </div>
</header>

<style>
  header {
    position: absolute;
    inset: 0 0 auto 0;
    height: 40px;
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding-left: 14px;
    z-index: 20;
  }

  .left {
    display: flex;
    align-items: center;
    gap: 10px;
    font-size: 12px;
    color: var(--muted);
  }

  .back {
    width: 32px;
    height: 32px;
    border: 0;
    border-radius: 6px;
    background: none;
    color: var(--text);
    display: flex;
    align-items: center;
    justify-content: center;
  }

  .back:hover {
    background: rgb(255 255 255 / 0.06);
  }

  .caption {
    display: flex;
    height: 40px;
  }

  .caption button {
    width: 46px;
    border: 0;
    background: none;
    color: var(--text);
    display: flex;
    align-items: center;
    justify-content: center;
  }

  .caption button:hover {
    background: rgb(255 255 255 / 0.08);
  }

  .caption .close:hover {
    background: #c42b1c;
  }

  /* « Connecter un compte » : sur une ligne, à côté de l'engrenage des réglages de l'app. */
  .caption .account {
    width: auto;
    align-self: center;
    height: 28px;
    margin-right: 6px;
    padding: 0 12px;
    gap: 8px;
    border-radius: 7px;
    background: var(--signal-strong);
    color: #fff;
    font-size: 13px;
    font-weight: 600;
    white-space: nowrap;
  }

  /* « Se connecter à {relais} » (« Dernier relais ») : une adresse longue est coupée, le libellé entier reste à
     l'accessibilité et dans l'infobulle. */
  .caption .account:not(.named) {
    max-width: 340px;
  }

  .caption .account:not(.named) .label {
    overflow: hidden;
    text-overflow: ellipsis;
  }

  /* Fenêtre étroite et avis au milieu : l'icône seule (libellé pour l'accessibilité), rien ne se chevauche. */
  @media (max-width: 1239px) {
    .caption .account.crowded {
      width: 32px;
      padding: 0;
      justify-content: center;
    }

    .caption .account.crowded .label,
    .caption .account.crowded .caret {
      display: none;
    }
  }

  .caption .account:hover:not(:disabled) {
    background: var(--signal-strong);
    filter: brightness(1.12);
  }

  /* Avec un compte : son nom, plus discret que « Connecter un compte », coupé s'il est long. */
  .caption .account.named {
    max-width: 240px;
    background: rgb(255 255 255 / 0.06);
    color: var(--text);
    font-weight: 500;
  }

  .caption .account.named:hover {
    background: rgb(255 255 255 / 0.1);
    filter: none;
  }

  .caption .account.named .caret {
    display: flex;
    color: var(--muted);
  }

  .caption .account.named .label {
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .anchor {
    position: relative;
    display: flex;
    align-items: center;
  }

  .menu {
    position: absolute;
    top: calc(100% + 2px);
    right: 6px;
    z-index: 30;
    min-width: 220px;
    max-width: 320px;
    padding: 6px;
    display: flex;
    flex-direction: column;
    border: 1px solid var(--line-2);
    border-radius: 12px;
    background: rgb(9 13 18 / 0.97);
    box-shadow: 0 16px 40px rgb(0 0 0 / 0.5);
  }

  .caption .menu button {
    width: auto;
    justify-content: flex-start;
    padding: 9px 12px;
    border-radius: 8px;
    font-size: 14px;
    text-align: left;
    white-space: nowrap;
  }

  .caption .menu button:hover:not(:disabled) {
    background: rgb(255 255 255 / 0.07);
  }

  .caption .menu button:disabled {
    color: var(--faint);
  }

  .caption .menu .danger {
    color: var(--bad, #ff6b6b);
  }

  .menu .title {
    padding: 8px 12px 4px;
    font-size: 12px;
    font-weight: 600;
    color: var(--muted);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .menu .confirm {
    margin: 0;
    padding: 8px 12px;
    font-size: 12px;
    line-height: 1.5;
    color: var(--muted);
    white-space: normal;
  }

  .menu .sep {
    height: 1px;
    margin: 6px 4px;
    background: var(--line);
  }

  .gear {
    position: relative;
    color: var(--muted) !important;
  }

  /* Une mise à jour attend. */
  .badge {
    position: absolute;
    top: 10px;
    right: 13px;
    width: 7px;
    height: 7px;
    border-radius: 4px;
    background: var(--signal);
    box-shadow: 0 0 8px var(--signal);
  }
</style>

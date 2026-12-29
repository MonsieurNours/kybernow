<!-- La fiche de l'ordinateur : son nom et sa teinte ici, ce que l'on sait de lui, et le retirer. -->
<script lang="ts">
  import { Button, Icon } from '$cristal'
  import { BlockThumb } from '$cristal/thumb'
  import { tx } from '$cristal/texts'
  import { setTint, tintOf } from '../cristal/tints.svelte'
  import { invoke } from '../lib/api'
  import { t } from '../lib/i18n/index.svelte'
  import { arrows } from './arrows'
  import type { Room } from './model.svelte'
  import { page } from './page.svelte'

  let { room, access, accountName, onremoved, onsaved, onfix }: { room: Room; access: string; accountName: string | null; onremoved: () => void; onsaved: () => void; onfix: () => void } = $props()
  const T = page.text
  const c = $derived(room.computer)
  const tint = $derived(tintOf(c.id))
  let error = $state('')
  let sure = $state(false)

  async function rename(e: Event & { currentTarget: HTMLInputElement }) {
    const name = e.currentTarget.value.trim()
    if (!name || name === c.name) return void (e.currentTarget.value = c.name)
    await invoke('rename_computer', { id: c.id, name }).then(onsaved, (x) => (error = String(x)))
  }
  const remove = () => invoke('remove_computer', { id: c.id }).then(onremoved, (x) => (error = String(x)))
  const pickTint = (k: 'spectre' | 'glacier') => (setTint(c.id, k), onsaved())
  /** Un ordinateur d'un compte : qui le donne. Appairé : le compte de cet appareil sur la Station. */
  const who = $derived(c.account ? [accountName ?? c.origin, c.relay_label].filter(Boolean).join(' · ') : access)
  /** Il répond mais n'accepte plus cet appareil : quoi, et la commande qui le règle. */
  const wrong = $derived(
    c.problem === 'reinstalled'
      ? { title: tx('link', 'start.reinstalled.thisDeviceNoLongerRecognises', { n: c.name }), text: tx('link', 'start.reinstalled.thatsNormalIfYouReinstalled'), action: tx('link', 'start.reinstalled.compareBeforeAndNow') }
      : c.problem && c.by_code
        ? { title: tx('link', 'errors.revoked.title'), text: tx('link', 'errors.revoked.text'), action: tx('link', 'errors.revoked.action') }
        : c.problem
          ? { title: tx('link', 'start.passwordChanged.thePasswordHasChanged'), text: tx('link', 'start.passwordChanged.noLongerAcceptsTheOne', { n: c.name }), action: tx('link', 'errors.password.action') }
          : null,
  )
  const facts = $derived([
    [T('computerCard.lignes.0'), c.info?.os || c.os, false],
    [T('computerCard.lignes.1'), c.info?.gpu ?? c.gpu, false],
    [T('computerCard.lignes.2'), c.address, true],
    [T('computerCard.lignes.3'), c.fingerprint_short, true],
    [T('computerCard.lignes.4'), who, false],
  ] as const)
</script>

{#if wrong}
  <div class="rg-verrou" role="alert">
    <Icon name="alerte" />
    <div><b>{wrong.title}</b><p>{wrong.text}</p></div>
    <Button size="small" kind="primary" onclick={onfix}>{wrong.action}</Button>
  </div>
{/if}
<div class="rg-fiche">
  <div class="rg-gros"><BlockThumb {tint} off={c.online === false} /></div>
  <div>
    <label class="champ"><span>{T('computerCard.nom')}</span><input value={c.name} maxlength="40" autocomplete="off" spellcheck="false" onchange={rename} /></label>
    <h4>{T('computerCard.teinte')}</h4>
    <p class="d2">{T('computerCard.teinteT')}</p>
    <div class="rg-teintes" role="radiogroup" tabindex="-1" aria-label={T('computerCard.teinte')} onkeydown={arrows}>
      {#each ['spectre', 'glacier'] as const as k (k)}<button type="button" role="radio" aria-checked={k === tint} tabindex={k === tint ? 0 : -1} onclick={() => pickTint(k)}><BlockThumb tint={k} />{tx('link', `teintes.${k}`)}</button>{/each}
    </div>
  </div>
</div>
<h3 class="rg-gt">{T('computerCard.infos')}</h3>
<dl class="rg-dl">
  {#each facts as [name, value, mono] (name)}{#if value}<div><dt>{name}</dt><dd class:mono>{value}</dd></div>{/if}{/each}
</dl>
{#if error}<p class="p-err" role="alert">{error}</p>{/if}
{#if !c.account}
  <div class="rg-ret">
    <p>{sure ? T('computerCard.confirme') : T('computerCard.retirer')}<small>{T('computerCard.retirerT')}</small></p>
    {#if sure}<Button size="small" onclick={remove}>{T('computerCard.oui')}</Button><Button size="small" kind="bare" onclick={() => (sure = false)}>{T('computerCard.non')}</Button>
    {:else}<Button size="small" onclick={() => (sure = true)}>{T('computerCard.oui')}</Button>{/if}
  </div>
{:else}
  <p class="d2 rg-pied">{t('settings.leaves_with_account')}</p>
{/if}

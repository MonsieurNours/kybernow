<!-- Une ligne de menu : picto et mots. `checked` : un choix, coché ou non, dit aux lecteurs d'écran ; `one` : un seul coché dans le menu. -->
<script lang="ts">
  import type { IconName } from '../../../brand/v3/produits/web/symboles.js'
  import Icon from './Icon.svelte'

  let {
    icon,
    label,
    onpick,
    danger = false,
    disabled = false,
    checked,
    one = false,
  }: { icon?: IconName; label: string; onpick: () => void; danger?: boolean; disabled?: boolean; checked?: boolean; one?: boolean } = $props()
  const role = $derived(checked === undefined ? 'menuitem' : one ? 'menuitemradio' : 'menuitemcheckbox')
</script>

<button type="button" {role} aria-checked={checked} tabindex="-1" class:danger {disabled} onclick={onpick}
  >{#if icon}<Icon name={icon} />{/if}<span>{label}</span>{#if checked}<Icon name="ok" class="check" />{/if}</button
>

<style>
  button {
    display: flex;
    align-items: center;
    gap: 13px;
    width: 100%;
    min-height: 46px;
    padding: 0 14px;
    border-radius: 10px;
    font-weight: 550;
    transition: background 0.15s;
  }
  button :global(.kn-pic) {
    color: var(--kn-muted);
  }
  button > :global(.check) {
    margin-left: auto;
    color: var(--kn-accent);
  }
  button:is(:hover, :focus-visible):not([disabled]) {
    background: color-mix(in srgb, var(--kn-text) 8%, transparent);
  }
  button:focus-visible {
    outline-offset: -2px;
  }
  .danger,
  .danger :global(.kn-pic) {
    color: var(--kn-bad);
  }
  button[disabled] {
    color: var(--kn-faint);
    cursor: default;
  }
</style>

<!-- Une ligne de menu : picto et mots. -->
<script lang="ts">
  import type { IconName } from '../../../brand/v3/produits/web/symboles.js'
  import Icon from './Icon.svelte'

  let { icon, label, onpick, danger = false, disabled = false }: { icon: IconName; label: string; onpick: () => void; danger?: boolean; disabled?: boolean } = $props()
</script>

<button type="button" role="menuitem" tabindex="-1" class:danger {disabled} onclick={onpick}><Icon name={icon} /><span>{label}</span></button>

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

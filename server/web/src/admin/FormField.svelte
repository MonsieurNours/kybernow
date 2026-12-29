<!-- Un champ d'un formulaire d'Admin : nom, saisie, refus avec son signe, aide. Refus et aide se lisent avec lui. -->
<script lang="ts">
  import type { HTMLInputAttributes } from 'svelte/elements'
  import { Icon } from '$cristal'

  let {
    label,
    value = $bindable(''),
    help,
    error,
    look = '',
    el = $bindable(null),
    ...rest
  }: HTMLInputAttributes & { label: string; value?: string; help?: string; error?: string | null; /** `court` : un code ; `fixe` : chasse fixe. */ look?: string; el?: HTMLInputElement | null } = $props()
  const id = $props.id()
</script>

<div class="field w-champ {look}" class:faux={!!error}>
  <label for={id}>{label}</label>
  <input {id} bind:this={el} bind:value autocomplete="off" aria-invalid={!!error || undefined} aria-describedby={[error && `${id}e`, help && `${id}a`].filter(Boolean).join(' ') || undefined} {...rest} />
  {#if error}<p class="kn-error" id="{id}e" role="alert"><Icon name="alerte" />{error}</p>{/if}
  {#if help}<p class="w-aide" id="{id}a">{help}</p>{/if}
</div>

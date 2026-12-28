<!-- Un champ avec son nom au-dessus, et son refus dessous. -->
<script lang="ts">
  import type { HTMLInputAttributes } from 'svelte/elements'

  let { label, value = $bindable(''), error = null, el = $bindable(null), ...rest }: HTMLInputAttributes & { label: string; value?: string; error?: string | null; el?: HTMLInputElement | null } = $props()
  const id = $props.id()
</script>

<label class="field" class:bad={!!error}>
  <span>{label}</span>
  <input bind:this={el} bind:value aria-invalid={!!error} aria-describedby={error ? id : undefined} autocomplete="off" spellcheck="false" {...rest} />
</label>
{#if error}<p class="kn-error" {id} role="alert">{error}</p>{/if}

<style>
  .field {
    display: block;
  }
  span {
    display: block;
    font-size: 14px;
    font-weight: 600;
    margin-bottom: 6px;
  }
  input {
    width: 100%;
    height: var(--kn-field-height);
    padding: 0 var(--kn-field-padding);
    border: 0;
    border-radius: var(--kn-r-field);
    background: var(--kn-band);
    box-shadow: inset 0 0 0 1px var(--kn-line-strong);
    font-size: 16px;
  }
  input::placeholder {
    color: var(--kn-faint);
    opacity: 1;
  }
  .bad input {
    box-shadow: inset 0 0 0 1.5px var(--kn-bad);
  }
  @media (forced-colors: active) {
    input {
      border: 1px solid CanvasText;
    }
  }
</style>

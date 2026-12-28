<!--
  Un champ avec son nom au-dessus, son aide et son refus dessous, tous deux lus avec lui. `options` en fait
  une liste, `rows` une zone de texte. Un `aria-describedby` de l'appelant s'ajoute, il ne remplace rien.
-->
<script lang="ts">
  import type { HTMLInputAttributes } from 'svelte/elements'
  import Icon from './Icon.svelte'

  let {
    label,
    value = $bindable(''),
    help,
    error = null,
    options,
    rows,
    el = $bindable(null),
    'aria-describedby': also,
    ...rest
  }: HTMLInputAttributes & {
    label: string
    value?: string
    help?: string
    error?: string | null
    options?: { value: string; label: string; disabled?: boolean }[]
    rows?: number
    el?: HTMLInputElement | HTMLSelectElement | HTMLTextAreaElement | null
  } = $props()
  const id = $props.id()
  const describedby = $derived([also, help && `${id}-help`, error && `${id}-error`].filter(Boolean).join(' ') || undefined)
  const shared = $derived({ ...rest, 'aria-invalid': !!error, 'aria-describedby': describedby } as Record<string, unknown>)
</script>

<label class="field" class:bad={!!error} class:list={!!options}>
  <span>{label}</span>
  {#if options}
    <select bind:this={el} bind:value {...shared}>{#each options as o (o.value)}<option value={o.value} disabled={o.disabled}>{o.label}</option>{/each}</select><Icon name="bas" />
  {:else if rows}
    <textarea bind:this={el} bind:value {rows} spellcheck="false" {...shared}></textarea>
  {:else}
    <input bind:this={el} bind:value autocomplete="off" spellcheck="false" {...shared} />
  {/if}
</label>
{#if help}<p class="help" id="{id}-help">{help}</p>{/if}
{#if error}<p class="kn-error" id="{id}-error" role="alert">{error}</p>{/if}

<style>
  .field {
    display: block;
    position: relative;
  }
  span {
    display: block;
    font-size: 14px;
    font-weight: 600;
    margin-bottom: 6px;
  }
  input,
  select,
  textarea {
    width: 100%;
    min-width: 0;
    height: var(--kn-field-height);
    padding: 0 var(--kn-field-padding);
    border: 0;
    border-radius: var(--kn-r-field);
    background: var(--kn-band);
    box-shadow: inset 0 0 0 1px var(--kn-line-strong);
    font-size: 16px;
  }
  textarea {
    display: block;
    height: auto;
    min-height: calc(var(--kn-field-height) * 2);
    padding-block: 11px;
    line-height: 1.45;
    resize: vertical;
  }
  select {
    appearance: none;
    padding-right: 42px;
    text-overflow: ellipsis;
  }
  select > option {
    background: var(--kn-surface);
    color: var(--kn-text);
  }
  .list > :global(.kn-pic) {
    position: absolute;
    right: var(--kn-field-padding);
    bottom: calc((var(--kn-field-height) - 1em) / 2);
    width: 1em;
    height: 1em;
    color: var(--kn-muted);
    pointer-events: none;
  }
  :is(input, textarea)::placeholder {
    color: var(--kn-faint);
    opacity: 1;
  }
  .bad :is(input, select, textarea) {
    box-shadow: inset 0 0 0 1.5px var(--kn-bad);
  }
  .help {
    margin-top: 6px;
    font-size: 14.5px;
    color: var(--kn-muted);
  }
  @media (forced-colors: active) {
    input,
    select,
    textarea {
      border: 1px solid CanvasText;
    }
    .bad :is(input, select, textarea) {
      border-width: 2px;
    }
  }
</style>

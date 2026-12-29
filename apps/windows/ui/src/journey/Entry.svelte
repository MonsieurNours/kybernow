<!-- Un champ d'un parcours : son nom, sa saisie, et dessous son aide ou son refus, à la même place. `secret` : « Afficher », le temps de relire. -->
<script lang="ts">
  import type { HTMLInputAttributes } from 'svelte/elements'
  import { tx } from '$cristal/texts'

  let { label, value = $bindable(''), help = '', error = null, secret = false, mono = false, tight = false, bad = false, el = $bindable(null), ...rest }: HTMLInputAttributes & {
    label: string
    value?: string
    help?: string
    error?: string | null
    secret?: boolean
    mono?: boolean
    /** Dans une fenêtre : plus petit, sans place gardée pour l'aide. */
    tight?: boolean
    /** En faute, sa raison est dite ailleurs. */
    bad?: boolean
    el?: HTMLInputElement | null
  } = $props()
  const id = $props.id()
  let shown = $state(false)
</script>

<label class="entry" class:bad={bad || !!error} class:tight>
  <span>{label}</span>
  <span class="in">
    <input bind:this={el} bind:value type={secret && !shown ? 'password' : 'text'} class:mono class:secret autocomplete="off" autocapitalize="off" spellcheck="false" aria-invalid={error ? true : undefined} aria-describedby="{id}-help" {...rest} />
    {#if secret}<button type="button" aria-pressed={shown} onclick={() => ((shown = !shown), el?.focus())}>{tx('link', shown ? 'start.common.hide' : 'start.common.show')}</button>{/if}
  </span>
  <small id="{id}-help" role="status" class:error={!!error}>{error || help}</small>
</label>

<style>
  .entry {
    display: block;
    max-width: 520px;
  }
  .entry > span:first-child {
    display: block;
    font-size: 14.5px;
    font-weight: 600;
    margin-bottom: 7px;
  }
  .in {
    position: relative;
    display: block;
  }
  input {
    width: 100%;
    height: 50px;
    padding: 0 16px;
    border: 0;
    border-radius: 10px;
    background: color-mix(in srgb, var(--kn-band) 82%, transparent);
    box-shadow: inset 0 0 0 1px var(--kn-line-strong);
    font-size: 17px;
  }
  input::placeholder {
    color: var(--kn-faint);
  }
  input:focus-visible {
    outline-offset: 1px;
  }
  .mono {
    font-family: var(--kn-font-mono);
    font-size: 15.5px;
    letter-spacing: -0.03em;
  }
  .secret {
    padding-right: 104px;
  }
  .in button {
    position: absolute;
    right: 4px;
    top: 3px;
    height: 44px;
    padding: 0 14px;
    border-radius: 8px;
    font-size: 14.5px;
    font-weight: 600;
    color: var(--kn-text-second);
  }
  .in button:hover {
    color: var(--kn-text);
  }
  .bad input {
    box-shadow: inset 0 0 0 1.5px var(--kn-bad);
  }
  small {
    display: block;
    min-height: 1.4em;
    margin-top: 7px;
    font-size: 14.5px;
    color: var(--kn-muted);
  }
  small.error {
    color: var(--kn-bad);
    font-weight: 550;
  }
  .tight {
    max-width: none;
  }
  .tight > span:first-child {
    font-size: 14px;
    margin-bottom: 6px;
  }
  .tight input {
    height: 46px;
    padding: 0 14px;
    background: var(--kn-band);
    font-size: 16px;
  }
  .tight .secret {
    padding-right: 100px;
  }
  .tight .in button {
    top: 1px;
  }
  .tight small {
    min-height: 0;
    margin-top: 5px;
    font-size: 14px;
  }
  .tight small:empty {
    display: none;
  }
  .tight .error {
    font-size: 16px;
    font-weight: 550;
  }
</style>

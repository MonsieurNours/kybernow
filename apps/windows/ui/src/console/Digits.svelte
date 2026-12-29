<!-- Un code en deux groupes, tapé d'un trait : « 4096 1873 ». -->
<script lang="ts">
  let { label, value = $bindable(''), of, help = '', error = null, disabled = false, oninput }: { label: string; value?: string; of: 6 | 8; help?: string; error?: string | null; disabled?: boolean; oninput?: () => void } = $props()
  const id = $props.id()
  const half = $derived(of / 2)
  const shown = $derived(value.length > half ? `${value.slice(0, half)} ${value.slice(half)}` : value)
  function typed(e: Event & { currentTarget: HTMLInputElement }) {
    value = e.currentTarget.value.replace(/\D/g, '').slice(0, of)
    e.currentTarget.value = shown
    oninput?.()
  }
</script>

<label class:bad={!!error}>
  <span>{label}</span>
  <input value={shown} {disabled} inputmode="numeric" autocomplete="one-time-code" placeholder={'0'.repeat(half) + ' ' + '0'.repeat(half)} aria-invalid={error ? true : undefined} aria-describedby="{id}-said" oninput={typed} />
</label>
<p id="{id}-said" class:error={!!error} role="status">{error || help}</p>

<style>
  label {
    display: block;
    width: 100%;
    margin-top: 20px;
  }
  span {
    display: block;
    font-size: 14px;
    font-weight: 600;
    margin-bottom: 6px;
  }
  input {
    width: 100%;
    height: 68px;
    border: 0;
    border-radius: var(--kn-r-field);
    background: var(--kn-band);
    box-shadow: inset 0 0 0 1px var(--kn-line-strong);
    font: 500 32px/1 var(--kn-font-mono);
    letter-spacing: 0.02em;
    text-align: center;
  }
  .bad input {
    box-shadow: inset 0 0 0 1.5px var(--kn-bad);
  }
  p {
    margin-top: 9px;
    min-height: 44px;
    color: var(--kn-text-second);
  }
  p.error {
    color: var(--kn-bad);
    font-weight: 550;
  }
</style>

<!-- Un interrupteur. Éteint et refusé : `disabled`, la raison écrite à côté par l'appelant. -->
<script lang="ts">
  let { label, labelledby, describedby, on, onchange, disabled = false }: { label?: string; labelledby?: string; describedby?: string; on: boolean; onchange: (on: boolean) => void; disabled?: boolean } = $props()
</script>

<button type="button" class="toggle" role="switch" aria-checked={on} aria-label={label} aria-labelledby={labelledby} aria-describedby={describedby} {disabled} onclick={() => onchange(!on)}><i></i></button>

<style>
  .toggle {
    position: relative;
    flex: none;
    width: 52px;
    height: 44px;
    display: inline-grid;
    place-items: center;
  }
  .toggle::before {
    content: '';
    width: var(--kn-toggle-width);
    height: var(--kn-toggle-height);
    border-radius: var(--kn-r-toggle);
    background: var(--kn-band);
    box-shadow: inset 0 0 0 1.5px var(--kn-faint);
    transition: 0.2s;
  }
  i {
    position: absolute;
    left: 7px;
    top: 13px;
    width: var(--kn-toggle-knob);
    height: var(--kn-toggle-knob);
    border-radius: var(--kn-r-knob);
    background: var(--kn-faint);
    transition:
      transform 0.2s var(--kn-ease-out),
      background 0.2s;
  }
  .toggle[aria-checked='true']::before {
    background: var(--kn-fill);
    box-shadow: none;
  }
  .toggle[aria-checked='true'] i {
    transform: translateX(var(--kn-toggle-travel));
    background: var(--kn-on-fill);
  }
  .toggle[disabled] {
    opacity: 0.45;
    cursor: default;
  }
  @media (forced-colors: active) {
    .toggle::before {
      border: 1.5px solid ButtonText;
    }
    .toggle,
    .toggle i {
      forced-color-adjust: none;
    }
  }
</style>

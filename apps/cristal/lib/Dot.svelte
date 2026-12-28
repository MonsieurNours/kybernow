<!-- Le voyant d'un état, toujours avec un mot à côté : plein, en ligne ; à moitié, en attente ; vide, éteint. -->
<script lang="ts" module>
  export type DotState = 'on' | 'waiting' | 'off' | 'alert'
</script>

<script lang="ts">
  let { state = 'on' }: { state?: DotState } = $props()
</script>

<i class="dot {state}" aria-hidden="true"></i>

<style>
  .dot {
    display: inline-block;
    flex: none;
    width: var(--kn-dot-scale);
    height: var(--kn-dot-scale);
    border-radius: var(--kn-r-dot);
    background: var(--kn-ok);
    border: 1.5px solid var(--kn-ok);
  }
  .waiting {
    border-color: var(--kn-accent);
    background: linear-gradient(135deg, var(--kn-accent) 50%, transparent 50%);
  }
  .off {
    background: none;
    border-color: var(--kn-faint);
  }
  .alert {
    border-color: var(--kn-warn);
    background: var(--kn-warn);
  }
  @media (forced-colors: active) {
    .dot {
      forced-color-adjust: none;
    }
  }
</style>

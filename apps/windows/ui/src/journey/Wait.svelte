<!-- Une attente : le voyant à moitié, ce qu'on attend, et ce qui se passera ensuite. -->
<script lang="ts">
  import { Dot } from '$cristal'

  let { text, more }: { text: string; more?: string } = $props()
</script>

<p role="status"><Dot state="waiting" /><span><b>{text}</b>{#if more}<small>{more}</small>{/if}</span></p>

<style>
  p {
    display: flex;
    align-items: baseline;
    gap: 12px;
  }
  b {
    font-weight: 600;
  }
  small {
    display: block;
    font-size: 15px;
    color: var(--kn-muted);
    margin-top: 2px;
  }
</style>

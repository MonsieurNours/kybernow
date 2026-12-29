<!-- Une durée qui s'écoule : la part qui reste, coupée comme le bloc. `urgent` : il faut faire vite. -->
<script lang="ts">
  let { left, urgent = false }: { left: number; urgent?: boolean } = $props()
</script>

<i class:urgent style:--p="{Math.max(0, Math.min(100, left * 100)).toFixed(1)}%" aria-hidden="true"></i>

<style>
  i {
    display: block;
    height: 12px;
    width: min(440px, 100%);
    margin-top: 22px;
    background: linear-gradient(90deg, var(--kn-accent) var(--p), color-mix(in srgb, var(--kn-text) 16%, transparent) 0);
    clip-path: polygon(12px 0, 100% 0, calc(100% - 12px) 100%, 0 100%);
  }
  .urgent {
    background: linear-gradient(90deg, var(--kn-warn) var(--p), color-mix(in srgb, var(--kn-text) 16%, transparent) 0);
  }
</style>

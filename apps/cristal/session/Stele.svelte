<!-- La stèle d'une console, en petit. Sa hauteur : la police. -->
<script lang="ts">
  import { blockUrl } from '../lib/urls'

  let { class: cls = '' }: { class?: string } = $props()
</script>

<i class="stele {cls}" aria-hidden="true" style:background-image="url({blockUrl('stele/petite-allumee-nuit')})"></i>

<style>
  .stele {
    display: inline-block;
    flex: none;
    width: 0.6em;
    height: 1em;
    background: center/100% 100% no-repeat;
  }
</style>

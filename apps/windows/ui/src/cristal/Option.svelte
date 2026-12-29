<!-- Une ligne à choisir d'une page : picto, mots, chevron. -->
<script lang="ts">
  import { Dot, Icon, type DotState, type IconName } from '$cristal'

  let { icon, title, text, dot, onpick }: { icon: IconName; title: string; text?: string; dot?: DotState; onpick: () => void } = $props()
</script>

<button type="button" onclick={onpick}>
  <span class="ico"><Icon name={icon} /></span>
  <span class="words"><b>{title}</b>{#if text}<small>{#if dot}<Dot state={dot} />{/if}{text}</small>{/if}</span>
  <span class="next"><Icon name="suite" /></span>
</button>

<style>
  button {
    display: flex;
    align-items: center;
    gap: 16px;
    min-width: 0;
    min-height: 68px;
    padding: 8px 18px 8px 16px;
    border-radius: 12px;
    background: color-mix(in srgb, var(--kn-surface) 62%, transparent);
    box-shadow: inset 0 0 0 1px var(--kn-line);
    transition:
      background 0.2s,
      box-shadow 0.2s;
  }
  button:hover {
    background: var(--kn-relief);
    box-shadow: inset 0 0 0 1px var(--kn-line-strong);
  }
  .ico {
    font-size: 19px;
    color: var(--kn-accent);
  }
  .words {
    flex: 1;
    min-width: 0;
  }
  b {
    display: block;
    font-weight: 620;
    font-size: 16.5px;
    line-height: 1.25;
  }
  small {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 14.5px;
    line-height: 1.3;
    color: var(--kn-muted);
    margin-top: 2px;
  }
  .next {
    color: var(--kn-muted);
    font-size: 13px;
  }
</style>

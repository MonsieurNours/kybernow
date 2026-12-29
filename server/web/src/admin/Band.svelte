<!-- Un avis en haut de la page, avec une action. `*mot*` en gras. -->
<script lang="ts">
  import { Button, Dot, Icon, Rich, type DotState, type IconName } from '$cristal'

  let {
    text,
    action,
    onpick,
    href,
    icon,
    dot = 'waiting',
    busy = false,
    tone = '',
  }: { text: string; action?: string; onpick?: () => void; href?: string; icon?: IconName; dot?: DotState; busy?: boolean; tone?: '' | 'muet' } = $props()
</script>

<div class="w-band {tone}" role="status">
  {#if icon}<Icon name={icon} />{:else}<Dot state={dot} />{/if}
  <p><Rich {text} /></p>
  {#if action}<Button size="small" {href} disabled={busy} onclick={onpick}>{action}</Button>{/if}
</div>

<!-- La session est finie : l'image rentre dans le bloc, deux gestes possibles. -->
<script lang="ts">
  import { Button } from '$cristal'
  import { tx } from '$cristal/texts'

  let { text, titles = false, game = false, again, home }: { text?: string; titles?: boolean; /** Une partie sur une console. */ game?: boolean; again?: () => void; home: () => void } = $props()
</script>

<div class="end kn-rise" class:titles>
  <h1>{game ? tx('games', 'common.gameEnded') : tx('link', 'end.title')}</h1>
  <p class="kn-second">{text ?? tx('link', 'end.text')}</p>
  <div class="acts">
    {#if again}<Button kind="primary" size="large" data-act="again" onclick={again}>{game ? tx('games', 'common.resumeTheGame') : tx('link', 'end.again')}</Button>{/if}
    <Button size="large" kind={again ? 'outline' : 'primary'} data-act="home" onclick={home}>{tx('link', 'end.home')}</Button>
  </div>
</div>

<style>
  .end {
    position: absolute;
    left: calc(var(--left) * 1px + 590px);
    top: calc(var(--top) * 1px + 176px);
    width: 640px;
  }
  .titles {
    left: calc(var(--left) * 1px + 474px);
    top: calc(var(--top) * 1px + 190px);
    width: 760px;
  }
  h1 {
    font-size: 64px;
    margin: 10px 0 12px -0.03em;
    letter-spacing: -0.03em;
    line-height: 1;
  }
  .titles h1 {
    font-size: 58px;
  }
  .acts {
    display: flex;
    gap: 10px;
    margin-top: 22px;
  }
</style>

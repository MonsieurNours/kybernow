<!-- Un point à voir : rien n'empêche d'installer, chaque solution est à côté. -->
<script lang="ts">
  import { Button, Icon } from '$cristal'
  import { tx } from '$cristal/texts'
  import { send } from './bridge'
  import { app, check } from './state.svelte'
</script>

<div class="list">
  {#each app.problems as p (p)}
    <div class="i-alert">
      <Icon name="alerte" />
      <div>
        <b>{tx('installer', `problems.${p}.title`)}</b>
        <p>{tx('installer', `problems.${p}.text`)} {tx('installer', `problems.${p}.solution`)}</p>
        {#if p === 'sound'}
          <div class="i-act"><Button size="small" onclick={() => send({ cmd: 'openUrl', url: 'https://store.steampowered.com/about/' })}>{tx('installer', 'problems.sound.action')}</Button></div>
        {/if}
      </div>
    </div>
  {/each}
  <Button kind="bare" size="small" icon="biais" onclick={check}>{tx('installer', 'checks.again')}</Button>
</div>

<style>
  .list {
    display: grid;
    gap: 10px;
    justify-items: start;
    padding-bottom: 12px;
  }
  .i-alert {
    width: 100%;
  }
</style>

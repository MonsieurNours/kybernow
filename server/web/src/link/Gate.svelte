<!-- Le mot de passe d'Admin, une fois par navigateur et par 12 h. -->
<script lang="ts">
  import { tick } from 'svelte'
  import { Button, Dot, Icon } from '$cristal'
  import { ApiError } from '../lib/api'
  import { t } from '../lib/i18n/index.svelte'
  import { errorText } from '../lib/store.svelte'
  import { backend } from './backend'
  import { w } from './text'

  let { hostname, notice = '', onDone, onJoin }: { hostname: string | null; notice?: string; onDone: () => void; onJoin: () => void } = $props()

  let password = $state('')
  let error = $state('')
  let busy = $state(false)
  let seen = $state(false)
  let input: HTMLInputElement

  async function submit(event: SubmitEvent) {
    event.preventDefault()
    if (!password || busy) return
    busy = true
    try {
      await backend.login(password)
      onDone()
    } catch (e) {
      // Trop d'essais : la Station dit combien attendre, son texte passe devant.
      error = e instanceof ApiError && e.status === 401 ? w('wrongPasswordCheckTheCapital') : errorText(e)
      await tick()
      input.focus()
    } finally {
      busy = false
    }
  }
</script>

<form class="col" onsubmit={submit} novalidate>
  {#if notice}<p class="said" role="status"><Icon name="ok" />{notice}</p>{/if}
  <p class="state"><Dot /><b>{hostname ?? t('web.app.thisComputer')}</b></p>
  <h1 class="ask">{w('openYourComputerInThis')}</h1>
  <p class="kn-second">{w('enterTheKybernowAdminPassword')}</p>
  <input type="text" name="username" autocomplete="username" value="console" hidden />
  <div class="pass">
    <label class="field" class:bad={!!error}><span>{w('password')}</span><input bind:this={input} name="password" type={seen ? 'text' : 'password'} autocomplete="current-password" bind:value={password} aria-describedby="g-say" aria-invalid={!!error || undefined} /></label>
    <Button kind="bare" aria-pressed={seen} onclick={() => (seen = !seen)}>{w(seen ? 'hide' : 'show')}</Button>
    <Button type="submit" kind="primary" size="large" disabled={busy}>{busy ? w('oneMoment') : t('web.gate.continue')}</Button>
  </div>
  {#if error}<p class="kn-error" id="g-say" role="alert">{error}</p>{:else}<p class="kn-second" id="g-say">{w('nothingToInstallTheConnection')}</p>{/if}
  <button type="button" class="link" onclick={onJoin}>{w('joinWithACode')}</button>
</form>

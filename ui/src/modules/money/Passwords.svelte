<!-- Passwords tried on new files. One is never shown again once saved. -->
<script lang="ts">
  import { tick } from 'svelte';
  import type { ScreenHost } from '../../lib/modules/types';
  import { SETTING } from '../../shell/setting-names';
  import type { MoneySavedPassword } from './types';

  let { passwords, host }: { passwords: MoneySavedPassword[]; host: ScreenHost } = $props();
  let name = $state('');
  let password = $state('');
  let wrong = $state('');

  let list = $state<HTMLElement>();
  let first = $state<HTMLInputElement>();
  // The button pressed goes with its password: the next one, or the form, takes the keyboard.
  async function remove(id: string) {
    const at = passwords.findIndex((p) => p.id === id);
    if (!(await host.act('password_remove', { id }))) return;
    await tick();
    const buttons = list?.querySelectorAll('button');
    (buttons?.[Math.min(at, buttons.length - 1)] ?? first)?.focus();
  }

  async function save(event: SubmitEvent) {
    event.preventDefault();
    wrong = !name.trim() ? 'Give it a name.' : !password ? 'Type the password.' : '';
    if (wrong) return;
    if (await host.act('password_save', { name: name.trim(), password })) {
      name = '';
      password = '';
    }
  }
</script>

<div class="group tx-sets" data-set={SETTING.moneyPasswords} bind:this={list}>
  <h3 class="sr">Saved passwords</h3>
  <p class="sub">Tried on every new file. They stay on your Mac and are never shown again.</p>
  {#each passwords as p (p.id)}
    <div class="set">
      <div class="l">
        <b>{p.name}</b>
        <small>{p.opened ? `Last opened ${p.opened}` : 'Has not opened a file yet'}</small>
      </div>
      <button type="button" class="btn danger" aria-label="Remove password {p.name}" disabled={host.off} onclick={() => remove(p.id)}>Remove</button>
    </div>
  {:else}
    <p class="sub">None saved.</p>
  {/each}
</div>
<form class="group tx-form" onsubmit={save}>
  <h3>Add a password</h3>
  <input class="field" bind:this={first} aria-label="What to call it" placeholder="What to call it, such as Harbour Card" bind:value={name} />
  <input class="field" type="password" aria-label="Password" placeholder="Password" autocomplete="off" bind:value={password} />
  {#if wrong}<p class="err" role="alert">{wrong}</p>{/if}
  <div class="actions"><button type="submit" class="btn" disabled={host.off}>Save password</button></div>
</form>

<!-- What Auto Apply works from: pausing, the profile, limits, resumes and sign-ins. -->
<script lang="ts">
  import Switch from '../../lib/design/Switch.svelte';
  import Row from '../../settings/Row.svelte';
  import { SETTING } from '../../shell/setting-names';
  import { useApp } from '../../shell/store.svelte';
  import { acts, type ApplyData } from './adapter';
  import { changer } from './change.svelte';
  import Limits from './Limits.svelte';
  import Profile from './Profile.svelte';
  import Resumes from './Resumes.svelte';

  const app = useApp();
  const change = changer(app);
  const data = $derived(app.moduleData('apply') as ApplyData);
  const profile = $derived(data.profile);

  let chooser = $state<HTMLInputElement>();

  async function chosen(input: HTMLInputElement) {
    const file = input.files?.[0];
    // What is in it holds passwords, so it is never shown or kept.
    const text = file ? await file.text() : null;
    input.value = '';
    if (text !== null) await change.run(acts.import(text));
  }

  function accept(event: MouseEvent & { currentTarget: HTMLElement }) {
    event.currentTarget.focus();
    app.confirm(
      'Use the imported profile?',
      'It replaces your profile and limits.',
      'Accept',
      () => void change.run(acts.importAccept()),
    );
  }

  function removeLogin(event: MouseEvent & { currentTarget: HTMLElement }, id: string, site: string) {
    event.currentTarget.focus();
    app.confirm(
      'Remove this sign-in?',
      `Talaria forgets how to sign in to ${site}.`,
      'Remove',
      () => void change.run(acts.loginRemove(id)),
    );
  }
</script>

{#if !data.list || !profile}
  <p class="sub" role="status">{app.offline ? 'Shown when your Mac answers.' : 'Reading'}</p>
{:else}
  <div class="group">
    <Row name={SETTING.applyPause} help="Nothing is applied while this is on." quiet>
      {#snippet control()}
        <Switch label={SETTING.applyPause} checked={data.list!.paused} disabled={change.off} onchange={(on) => change.run(on ? acts.pause() : acts.resume())} />
      {/snippet}
    </Row>
  </div>
  {#if change.refused}<p class="err" role="alert">{change.refused}</p>{/if}
  {#if profile.importWaiting}
    <div class="group">
      <h3>An imported profile is waiting</h3>
      <p class="sub">Nothing uses it until you accept it. Accepting replaces your profile.</p>
      <div class="actions"><button type="button" class="btn primary" disabled={change.off} onclick={accept}>Accept</button></div>
    </div>
  {/if}

  <Profile {profile} {change} />
  <div class="actions">
    <button type="button" class="btn" disabled={change.off} onclick={() => chooser?.click()}>Import a profile</button>
    <input class="sr" type="file" accept=".json,application/json" tabindex="-1" aria-label="Profile file" bind:this={chooser} onchange={(e) => chosen(e.currentTarget)} />
  </div>

  <Limits limits={profile.limits} {change} />
  <Resumes resumes={profile.resumes} {change} />

  <div class="group" data-set={SETTING.applyLogins}>
    <h3>Sign-ins</h3>
    <p class="sub">
      Accounts on job sites. Passwords are never shown.
      {profile.signUp ? 'New accounts are made when a site asks.' : 'No new accounts are made: there is no default address and password yet.'}
    </p>
    {#each profile.logins as login (login.id)}
      <div class="set">
        <div class="l">
          <b>{login.site}</b>
          <small>{login.username}{login.google ? ', with Google' : ''}{login.company ? `, ${login.company}` : ''}</small>
        </div>
        <button type="button" class="btn danger" aria-label="Remove sign-in for {login.site}" disabled={change.off} onclick={(e) => removeLogin(e, login.id, login.site)}>Remove</button>
      </div>
    {:else}
      <p class="sub">None yet.</p>
    {/each}
  </div>
{/if}

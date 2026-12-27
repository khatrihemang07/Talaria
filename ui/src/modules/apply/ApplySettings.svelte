<!--
  What Auto Apply works from. The page pauses it and leads to a subpage each for the profile,
  limits, resumes and sign-ins.
-->
<script lang="ts">
  import type { Snippet } from 'svelte';
  import Switch from '../../lib/design/Switch.svelte';
  import LinkRow from '../../settings/LinkRow.svelte';
  import Row from '../../settings/Row.svelte';
  import { SETTING } from '../../shell/setting-names';
  import { modulePane } from '../../shell/settings-index';
  import { useApp } from '../../shell/store.svelte';
  import { acts, type ApplyData } from './adapter';
  import { changer } from './change.svelte';
  import Limits from './Limits.svelte';
  import Profile from './Profile.svelte';
  import Resumes from './Resumes.svelte';
  import WaitingImport from './WaitingImport.svelte';
  import { summaries } from './words';

  let { subpage, rest }: { subpage: string | null; rest?: Snippet } = $props();
  const app = useApp();
  // One for each part, so that a refusal is said beside what was refused.
  const pausing = changer(app);
  const profiling = changer(app);
  const importing = changer(app);
  const limiting = changer(app);
  const resuming = changer(app);
  const signing = changer(app);
  const data = $derived(app.moduleData('apply') as ApplyData);
  const profile = $derived(data.profile);
  const summary = $derived(profile && summaries(profile));
  const PARTS = [
    ['profile', SETTING.applyProfile],
    ['limits', SETTING.applyLimits],
    ['resumes', SETTING.applyResumes],
    ['logins', SETTING.applyLogins],
  ] as const;

  let chooser = $state<HTMLInputElement>();

  async function chosen(input: HTMLInputElement) {
    const file = input.files?.[0];
    // What is in it holds passwords, so it is never shown or kept.
    const text = file ? await file.text() : null;
    input.value = '';
    if (text === null || !(await importing.run(acts.import(text)))) return;
    // What came in waits on the page, to be read through.
    if (data.profile?.waiting) app.settingsPane = modulePane('apply');
  }

  function removeLogin(event: MouseEvent & { currentTarget: HTMLElement }, id: string, site: string) {
    event.currentTarget.focus();
    app.confirm(
      'Remove this sign-in?',
      `Talaria forgets how to sign in to ${site}.`,
      'Remove',
      () => void signing.run(acts.loginRemove(id)),
    );
  }
</script>

{#if !data.list || !profile}
  <p class="sub" role="status">{app.offline ? 'Shown when your Mac answers.' : 'Reading'}</p>
  {#if !subpage}{@render rest?.()}{/if}
{:else if subpage === 'profile'}
  <Profile {profile} change={profiling} />
  <div class="actions">
    <button type="button" class="btn" disabled={importing.off} onclick={() => chooser?.click()}>Import a profile</button>
    <input class="sr" type="file" accept=".json,application/json" tabindex="-1" aria-label="Profile file" bind:this={chooser} onchange={(e) => chosen(e.currentTarget)} />
  </div>
  {#if importing.refused}<p class="err" role="alert">{importing.refused}</p>{/if}
{:else if subpage === 'limits'}
  <Limits limits={profile.limits} change={limiting} />
{:else if subpage === 'resumes'}
  <Resumes resumes={profile.resumes} change={resuming} />
{:else if subpage === 'logins'}
  <div class="group" data-set={SETTING.applyLogins}>
    <h3 class="sr">Sign-ins</h3>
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
        <button type="button" class="btn danger" aria-label="Remove sign-in for {login.site}" disabled={signing.off} onclick={(e) => removeLogin(e, login.id, login.site)}>Remove</button>
      </div>
    {:else}
      <p class="sub">None yet.</p>
    {/each}
    {#if signing.refused}<p class="err" role="alert">{signing.refused}</p>{/if}
  </div>
{:else}
  <div class="group">
    <Row name={SETTING.applyPause} help="Nothing is applied while this is on." quiet>
      {#snippet control()}
        <Switch label={SETTING.applyPause} checked={data.list!.paused} disabled={pausing.off} onchange={(on) => pausing.run(on ? acts.pause() : acts.resume())} />
      {/snippet}
    </Row>
  </div>
  {#if pausing.refused}<p class="err" role="alert">{pausing.refused}</p>{/if}
  {@render rest?.()}
  {#if profile.waiting}<WaitingImport waiting={profile.waiting} change={importing} />{/if}
  <div class="group">
    {#each PARTS as [part, name] (part)}
      <LinkRow to={modulePane('apply', part)} {name} summary={summary![part]} />
    {/each}
  </div>
{/if}

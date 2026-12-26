<!-- A profile brought from elsewhere, to be read through before anything uses it. -->
<script lang="ts">
  import { useApp } from '../../shell/store.svelte';
  import { acts } from './adapter';
  import type { Changer } from './change.svelte';
  import type { ApplyWaiting } from './types';
  import { byGroup, conflictValue, counted } from './words';

  let { waiting, change }: { waiting: ApplyWaiting; change: Changer } = $props();
  const app = useApp();

  const holds = $derived(
    [
      counted(waiting.facts.length, 'fact'),
      counted(waiting.logins, 'sign-in'),
      ...(waiting.gaps.length ? [counted(waiting.gaps.length, 'gap')] : []),
      ...(waiting.conflicts.length ? [counted(waiting.conflicts.length, 'conflict')] : []),
    ].join(', '),
  );
  const limits = $derived.by(() => {
    const { maxYears, places, remote, graduationYear } = waiting.limits;
    const all = [
      maxYears === null ? '' : `up to ${counted(maxYears, 'year')}`,
      places.join(', '),
      remote ? 'remote' : 'no remote',
      graduationYear === null ? '' : `graduated ${graduationYear}`,
    ].filter(Boolean);
    const line = all.join(', ');
    return `${line[0]!.toUpperCase()}${line.slice(1)}.`;
  });

  function accept(event: MouseEvent & { currentTarget: HTMLElement }) {
    event.currentTarget.focus();
    app.confirm(
      'Use the imported profile?',
      'It replaces your profile and limits.',
      'Accept',
      () => void change.run(acts.importAccept()),
    );
  }
</script>

<section class="group waiting" aria-label="Imported profile">
  <h3>An imported profile is waiting</h3>
  <p>{holds}.{waiting.signUp ? ' New accounts can be made.' : ''}</p>
  <p class="sub">{limits}</p>
  {#each byGroup(waiting.facts) as [group, facts] (group)}
    <details class="fold given">
      <summary>{group}, {counted(facts.length, 'fact')}</summary>
      <dl>
        {#each facts as fact (fact.id)}
          <div>
            <dt>{fact.name}{fact.company ? ` (for ${fact.company} only)` : ''}</dt>
            <dd class="sel">{fact.value}</dd>
          </div>
        {/each}
      </dl>
    </details>
  {/each}
  {#if waiting.conflicts.length}
    <p class="label">To settle after accepting</p>
    <ul class="facts">
      {#each waiting.conflicts as c (c.name)}
        <li><span>{c.name}: {c.values.map((v) => conflictValue(v).value).join(' or ')}</span></li>
      {/each}
    </ul>
  {/if}
  <p class="sub">Nothing uses it until you accept it. Accepting replaces your profile.</p>
  <div class="actions">
    <button type="button" class="btn primary" disabled={change.off} onclick={accept}>Accept</button>
    <button type="button" class="btn" disabled={change.off} onclick={() => change.run(acts.importDrop())}>Discard</button>
  </div>
</section>

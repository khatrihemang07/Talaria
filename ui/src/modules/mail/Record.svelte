<!-- What Talaria knows of an item beyond its mail: the talk so far, how it ended, what needs doing. -->
<script lang="ts">
  import Icon from '../../lib/design/Icon.svelte';
  import type { About } from './about';
  import { acts } from './adapter';
  import type { Screen } from './view.svelte';

  let { screen, about }: { screen: Screen; about: About } = $props();
  const host = $derived(screen.host);
  const act = (change: { name: string; input: unknown }) => void host.act(change.name, change.input);
</script>

{#if about.said.length || about.asking.state !== 'idle' || about.offerIgnore}
  <div class="f-talk" aria-live="polite">
    {#each about.said as said, i (i)}
      <div class="f-said" class:you={said.who === 'you'}>
        <span class="sr">{said.who === 'you' ? 'You: ' : 'Talaria: '}</span>
        <p>{said.text}</p>
      </div>
    {/each}
    {#if about.asking.state === 'busy'}<div class="f-said"><p>Thinking</p></div>
    {:else if about.asking.state === 'failed'}<p class="err">{about.asking.reason}</p>{/if}
    {#if about.offerIgnore && !about.ignored}
      <button type="button" class="f-verb" disabled={host.off} onclick={() => act(acts.ignore(about.offerIgnore!))}>Ignore {about.offerIgnore}</button>
    {/if}
  </div>
{/if}
{#if about.done || about.dropped}
  <div class="f-status">
    <Icon name={about.dropped ? 'ban' : 'check'} />
    <b>{about.dropped ? 'Not doing it' : 'Done'}</b>
    <span>{about.dropped && about.reason ? `“${about.reason}”` : ''}</span>
    <button type="button" class="link" disabled={host.off} onclick={() => screen.reopen(about.id)}>Put back</button>
  </div>
{/if}

<!-- Questions the mail itself answers, to be asked with a press. -->
<script lang="ts">
  import Icon from '../../lib/design/Icon.svelte';
  import { acts } from './adapter';
  import type { Screen } from './view.svelte';

  let { screen, id, questions }: { screen: Screen; id: string; questions: string[] } = $props();
  const host = $derived(screen.host);
  function ask(question: string) {
    const change = acts.say(id, question);
    void host.act(change.name, change.input);
  }
</script>

{#each questions as question (question)}
  <button type="button" disabled={host.off} onclick={() => ask(question)}><Icon name="sparkle" /><span>{question}</span></button>
{/each}

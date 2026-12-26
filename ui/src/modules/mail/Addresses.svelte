<!-- Every address a mail goes to, so a name cannot stand for one the user did not expect. -->
<script lang="ts">
  import type { MailPerson } from './types';

  let { people }: { people: MailPerson[] } = $props();
</script>

<span class="to">To {#each people as person, i (i)}{i ? ', ' : ''}{person.name}{#if person.name}<span class="addr">{` <${person.address}>`}</span>{:else}{person.address}{/if}{/each}</span>

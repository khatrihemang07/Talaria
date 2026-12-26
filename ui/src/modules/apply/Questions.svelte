<!-- Every open question, once each. -->
<script lang="ts">
  import type { BodyHost, ItemRead } from '../../lib/modules/types';
  import QuestionList from './QuestionList.svelte';
  import type { ApplyQuestions } from './types';

  let { read, host }: { read: ItemRead<ApplyQuestions>; host: BodyHost } = $props();
  const questions = $derived(read.value?.questions);
</script>

{#if questions?.length}
  <QuestionList {questions} {host} />
{:else if questions}
  <p>Nothing is left to answer.</p>
{:else if read.state === 'offline'}
  <p class="sub" role="status">That is not in the saved copy.</p>
{:else if read.state === 'failed'}
  <p class="err" role="alert">{read.reason}</p>
{:else}
  <p class="sub" role="status">Reading</p>
{/if}

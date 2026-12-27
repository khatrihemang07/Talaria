<!-- A group's heading folds it. Ready starts from here, the queue pauses, questions are answered. -->
<script lang="ts">
  import Icon from '../../lib/design/Icon.svelte';
  import type { ScreenHost } from '../../lib/modules/types';
  import { acts, type ApplyData, QUESTIONS } from './adapter';
  import type { ApplyGroup, ApplyRow } from './types';
  import { type ApplyView, filtered, PICKED_KEY } from './view';
  import { dayName, STAGES } from './words';

  let {
    host,
    data,
    view,
    group,
    rows,
    picked,
    open,
    onfold,
  }: {
    host: ScreenHost;
    data: ApplyData;
    view: ApplyView;
    group: ApplyGroup;
    rows: ApplyRow[];
    picked: string[];
    open: boolean;
    onfold: () => void;
  } = $props();

  const stage = $derived(STAGES.find((s) => s.id === group.id));
  const name = $derived(stage?.name ?? dayName(group.id, host.now.date));
  const list = $derived(data.list!);

  const chosen = $derived(picked.filter((id) => rows.some((r) => r.id === id)));
  /** Jobs the user stopped are never part of Start all. */
  const untouched = $derived(rows.filter((r) => !r.again));
  const startable = $derived(
    chosen.length || (filtered(view) ? untouched.length : group.count - (rows.length - untouched.length)),
  );

  async function start() {
    // None named is every one the user has not stopped, shown or not; a filter narrows that.
    const ids = chosen.length ? chosen : filtered(view) ? untouched.map((r) => r.id) : [];
    const { name, input } = acts.start(ids);
    if (await host.act(name, input)) host.setDraft(PICKED_KEY, undefined);
  }
  const pause = () => {
    const { name, input } = acts.pause();
    void host.act(name, input);
  };
</script>

<div class="ghead" role={host.phone ? undefined : 'row'}>
  <div role={host.phone ? undefined : 'cell'}>
    <button type="button" class="gfold" aria-expanded={open} onclick={onfold}>
      <Icon name={open ? 'down' : 'chevron'} /><b>{name}</b><span class="n">{group.count}</span>
    </button>
    {#if group.id === 'ready' && startable > 0}
      <button type="button" class="btn" disabled={host.off} onclick={start}>Start {startable}</button>
    {:else if group.id === 'queued' && !list.paused}
      <button type="button" class="btn plain" disabled={host.off} onclick={pause}>Pause</button>
    {:else if group.id === 'needs_you' && list.questions}
      <button type="button" class="btn plain" onclick={() => host.open(QUESTIONS)}>{list.questions === 1 ? '1 question' : `${list.questions} questions`}</button>
    {/if}
  </div>
</div>

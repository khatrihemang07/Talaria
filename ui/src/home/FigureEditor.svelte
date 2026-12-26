<!-- The same editor serves the Home panel and Settings, Appearance. -->
<script lang="ts">
  import { tick } from 'svelte';
  import Icon from '../lib/design/Icon.svelte';
  import Switch from '../lib/design/Switch.svelte';
  import { useApp } from '../shell/store.svelte';

  const app = useApp();
  let over = $state('');
  let root = $state<HTMLElement>();
  const ids = $derived(app.figureIds);

  async function move(id: string, to: number, focus: 'up' | 'down') {
    app.moveFigure(id, to);
    await tick();
    // At the end of the list the pressed button is disabled, so take its opposite.
    const last = app.figureIds.length - 1;
    const side = to <= 0 ? 'down' : to >= last ? 'up' : focus;
    root?.querySelector<HTMLElement>(`[data-f="${side}-${id}"]`)?.focus();
  }
</script>

<div bind:this={root}>
  {#each ids as id, i (id)}
    <!-- The switch is the control; a press elsewhere on the row is a pointer shortcut. -->
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
    <div
      class="erow"
      class:over={over === id}
      role="group"
      aria-label={app.nameOf(id)}
      draggable={!app.offline}
      onclick={(e) => {
        // The name is part of the switch's target; the buttons keep their own.
        if ((e.target as Element).closest('button')) return;
        app.showFigure(id, app.settings.figuresHidden.includes(id));
      }}
      ondragstart={(e) => {
        e.dataTransfer?.setData('text/plain', id);
        if (e.dataTransfer) e.dataTransfer.effectAllowed = 'move';
      }}
      ondragover={(e) => {
        e.preventDefault();
        over = id;
      }}
      ondragleave={() => (over = '')}
      ondrop={(e) => {
        e.preventDefault();
        over = '';
        const other = e.dataTransfer?.getData('text/plain');
        if (other) app.moveFigure(other, i);
      }}
    >
      <span class="grip" aria-hidden="true"><Icon name="grip" /></span>
      <span class="nm">{app.nameOf(id)}</span>
      <button type="button" class="ibtn" aria-label="Move {app.nameOf(id)} up" data-f="up-{id}" disabled={app.offline || i === 0} onclick={() => move(id, i - 1, 'up')}>
        <Icon name="up" />
      </button>
      <button type="button" class="ibtn" aria-label="Move {app.nameOf(id)} down" data-f="down-{id}" disabled={app.offline || i === ids.length - 1} onclick={() => move(id, i + 1, 'down')}>
        <Icon name="down" />
      </button>
      <Switch label="Show {app.nameOf(id)} figures" disabled={app.offline} checked={!app.settings.figuresHidden.includes(id)} onchange={(v) => app.showFigure(id, v)} />
    </div>
  {/each}
</div>

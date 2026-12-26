<!-- Everything that has changed, newest first, a day at a time. -->
<script lang="ts">
  import { onMount, tick } from 'svelte';
  import { dayBefore, longDate } from '../shell/dates';
  import { useApp } from '../shell/store.svelte';
  import type { ActivityEntry } from '../lib/client/bindings';
  import ActivityRow from './ActivityRow.svelte';

  const app = useApp();
  const activity = app.activity;
  let end = $state<HTMLElement>();

  const days = $derived.by(() => {
    const out: { date: string; heading: string; entries: ActivityEntry[] }[] = [];
    for (const entry of activity.entries) {
      const date = entry.at.slice(0, 10);
      if (out.at(-1)?.date !== date) {
        const today = app.now.date;
        const heading =
          date === today ? 'Today' : date === dayBefore(today) ? 'Yesterday' : longDate(date);
        const year = date.slice(0, 4) === today.slice(0, 4) ? '' : ` ${date.slice(0, 4)}`;
        out.push({ date, heading: heading + year, entries: [] });
      }
      out.at(-1)!.entries.push(entry);
    }
    return out;
  });
  const moduleName = (id: string) => (id === 'talaria' ? 'Talaria' : app.nameOf(id));

  // Entries arriving above must not move what is being read.
  $effect.pre(() => {
    void activity.entries;
    const scroller = document.getElementById('scroll');
    if (!scroller?.scrollTop) return;
    const top = scroller.getBoundingClientRect().top;
    const anchor = [...scroller.querySelectorAll('[data-entry]')].find(
      (row) => row.getBoundingClientRect().bottom > top,
    );
    if (!anchor) return;
    const was = anchor.getBoundingClientRect().top;
    void tick().then(() => {
      if (anchor.isConnected) scroller.scrollTop += anchor.getBoundingClientRect().top - was;
    });
  });

  // Older entries come as the end is reached; the button stays for keyboards and short windows.
  $effect(() => {
    if (!end || typeof IntersectionObserver === 'undefined') return;
    const watcher = new IntersectionObserver((seen) => {
      if (seen.some((s) => s.isIntersecting)) void activity.more();
    });
    watcher.observe(end);
    return () => watcher.disconnect();
  });

  onMount(() => {
    if (!activity.loaded) void activity.load();
  });
</script>

<div class="activitypage">
  <div class="afilters" role="search">
    <input
      class="field"
      type="search"
      aria-label="Search activity"
      placeholder="Search activity"
      value={activity.filter.words}
      oninput={(e) => activity.set({ words: e.currentTarget.value })}
      onkeydown={(e) => {
        if (e.key !== 'Escape') return;
        e.preventDefault();
        e.currentTarget.blur();
      }}
    />
    <select class="field" aria-label="Module" value={activity.filter.module} onchange={(e) => activity.set({ module: e.currentTarget.value })}>
      <option value="">All modules</option>
      {#each activity.modules as id (id)}<option value={id}>{moduleName(id)}</option>{/each}
    </select>
    <select class="field" aria-label="Device" value={activity.filter.device} onchange={(e) => activity.set({ device: e.currentTarget.value })}>
      <option value="">All devices</option>
      {#each activity.devices as name (name)}<option value={name}>{name}</option>{/each}
    </select>
  </div>

  {#each days as day (day.date)}
    <section aria-label={day.heading}>
      <div class="sh"><h2>{day.heading}</h2></div>
      <div class="compactrow list">
        {#each day.entries as entry (entry.id)}
          <ActivityRow {entry} when={entry.at.slice(11, 16)} />
        {/each}
      </div>
    </section>
  {:else}
    {#if !activity.loaded}
      <p class="quiet" role="status">
        {app.offline ? 'Activity can be read when your Mac answers.' : activity.failed || 'Reading Activity'}
      </p>
    {:else if activity.filtered}
      <div class="empty">
        <h2>Nothing matches</h2>
        <p>Try other words, or show everything.</p>
        <button type="button" class="btn" onclick={() => activity.set({ module: '', device: '', words: '' })}>Clear filters</button>
      </div>
    {:else}
      <div class="empty">
        <h2>Nothing has happened yet</h2>
        <p>What you and your modules change appears here.</p>
      </div>
    {/if}
  {/each}
  {#if activity.next !== null}
    <div class="more" bind:this={end}>
      <button type="button" class="btn" disabled={app.offline} onclick={() => activity.more()}>Load more</button>
    </div>
  {/if}
</div>

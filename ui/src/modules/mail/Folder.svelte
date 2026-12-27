<!-- A folder's page: its sections, each in its form. -->
<script lang="ts">
  import Icon from '../../lib/design/Icon.svelte';
  import { acts, type Item } from './adapter';
  import Banking from './Banking.svelte';
  import { total } from './format';
  import Items from './Items.svelte';
  import type { Form } from './Row.svelte';
  import Senders from './Senders.svelte';
  import type { MailSectionItems } from './types';
  import type { Screen } from './view.svelte';

  let { screen }: { screen: Screen } = $props();
  const folder = $derived(screen.data.folder);
  const sections = $derived((folder?.sections ?? []).filter((s) => s.items.length || s.archived));
  /** Only where what is archived is settled: bills, payments and things always stay. */
  const hides = (s: MailSectionItems) => ['mail', 'offer', 'code'].includes(s.form);
  const shown = $derived(screen.view.archived);
  function archived(s: MailSectionItems) {
    screen.unfolded[s.id] = true;
    screen.host.setView({ archived: shown === s.id ? undefined : s.id }, { keepPages: true });
  }
  const there = (s: MailSectionItems) => s.items.length - (shown === s.id ? s.archived : 0);
  const single = $derived((folder?.sections.length ?? 0) === 1);
  const phone = $derived(screen.host.phone);

  /** A list of offers starts closed, and so does what its folder folds. */
  const isOpen = (s: MailSectionItems) => screen.unfolded[s.id] ?? !(s.folded || s.form === 'offer');
  const toggle = (s: MailSectionItems) => (screen.unfolded[s.id] = !isOpen(s));

  function formOf(s: MailSectionItems): Form {
    if (s.form === 'bill') return 'bill';
    if (s.form === 'payment') return 'pay';
    if (s.form === 'code') return 'code';
    if (s.id === 'jobs/applications') return 'app';
    if (s.id === 'shopping/arriving') return 'coming';
    if (s.form === 'thing') return 'order';
    return 'line';
  }
  /** What asks something of the user, soonest first, is set out as such. */
  const split = (s: MailSectionItems): { items: Item[]; form: Form }[] => {
    const form = formOf(s);
    // What is no order, with no steps to show, is a row like any other.
    if (form === 'order')
      return s.items.map((i) => ({ items: [i], form: i.steps ? 'order' : 'line' }));
    if (form !== 'line') return [{ items: s.items, form }];
    const asks = s.items
      .filter((i) => i.need)
      .sort((a, b) => (a.need!.by ?? '9').localeCompare(b.need!.by ?? '9'));
    return [
      { items: asks, form: 'todo' },
      { items: s.items.filter((i) => !i.need), form: 'line' },
    ];
  };
  const senders = (items: Item[]) => [...new Map(items.map((i) => [i.who, i])).values()];
  const archiveAll = (s: MailSectionItems) => {
    const ids = s.items.slice(0, 200).map((i) => i.id);
    void screen.change(acts.archiveAll(ids), ids, true);
  };
</script>

{#snippet further(s: MailSectionItems)}
  {#if s.more}
    <div class="f-end"><button type="button" class="f-quiet" disabled={screen.host.off} onclick={() => screen.further(s.id)}>Show {s.more.toLocaleString('en-US')} more</button></div>
  {/if}
{/snippet}

{#if folder}
  {#if !sections.length}
    <div class="empty"><h2>Nothing in {folder.name}</h2><p>New mail that fits this folder will show here.</p></div>
  {/if}
  {#each sections as s (s.id)}
    {#if s.id === 'banking/to-pay'}
      <Banking {screen} due={s} paid={folder.sections.find((x) => x.id === 'banking/payments')} />
      {@render further(s)}
    {:else}
      <section aria-label={s.name} data-section={s.id}>
        {#if !single && s.form !== 'offer'}
          <div class="f-h">
            <button type="button" class="f-fold" aria-expanded={isOpen(s)} onclick={() => toggle(s)}>
              <h3>{s.name}</h3><Icon name={isOpen(s) ? 'down' : 'chevron'} />
            </button>
            <span class="f-num">{s.items.length + s.more}</span><i></i>
            {#if s.form === 'payment'}<span class="f-total">{total(s.items.map((i) => i.amount)) ?? ''}</span>{/if}
          </div>
        {:else if !single}
          <div class="f-h"><h3>{s.name}</h3><span class="f-num">{s.items.length + s.more}</span><i></i></div>
        {/if}
        {#if s.form === 'offer' && s.items.length}
          <div class="f-row bundle f-offers">
            <span class="f-pick"><span class="f-tile"><Icon name="tag" /></span></span>
            <button type="button" class="f-hit" data-item="group:{s.id}" aria-expanded={isOpen(s)} aria-label="{isOpen(s) ? 'Hide' : 'Show'} {s.name}, {s.items.length}" onclick={() => toggle(s)}>
              <Senders senders={senders(s.items)} host={screen.host} most={phone ? 2 : 4} />
              <span class="f-show"><Icon name={isOpen(s) ? 'up' : 'down'} /></span>
            </button>
            {#if there(s) > 0}<span class="f-slot"><button type="button" class="f-verb" disabled={screen.host.off} onclick={() => archiveAll(s)}>Archive all</button></span>{/if}
          </div>
        {/if}
        {#if isOpen(s)}
          <div class="f-group" class:f-soft={s.id === 'shopping/arriving'}>
            {#each split(s) as part, i (i)}<Items {screen} items={part.items} form={part.form} />{/each}
          </div>
          {@render further(s)}
        {/if}
        {#if hides(s) && s.archived}
          <div class="f-end"><button type="button" class="f-quiet" onclick={() => archived(s)}>{shown === s.id ? 'Hide archived' : `Show ${s.archived} archived`}</button></div>
        {/if}
      </section>
    {/if}
  {/each}
{:else}
  <div class="empty"><h2>That folder is no longer there</h2><p>Its mail is where it was moved or merged.</p></div>
{/if}

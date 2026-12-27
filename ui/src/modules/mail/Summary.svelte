<!-- At the right, the selected row without opening it: the mail's short form, or a folder's. -->
<script lang="ts">
  import { untrack } from 'svelte';
  import Icon from '../../lib/design/Icon.svelte';
  import Ask from './Ask.svelte';
  import { aboutOf } from './about';
  import { acts, allItems, type Conversation, conversation, type Item } from './adapter';
  import Big from './Big.svelte';
  import Decide from './Decide.svelte';
  import Face from './Face.svelte';
  import { folderIcon, mails } from './folder-kit.svelte';
  import { dueTone, rowWhen, stepDay } from './format';
  import Offer from './Offer.svelte';
  import Questions from './Questions.svelte';
  import Record from './Record.svelte';
  import type { MailFolderView } from './types';
  import type { Screen } from './view.svelte';
  import Why from './Why.svelte';

  let { screen }: { screen: Screen } = $props();
  const host = $derived(screen.host);
  const key = $derived(screen.selected);
  const readAgain = (of: string) => {
    const { name, input } = acts.readAgain(of);
    void host.act(name, input);
  };
  const group = $derived(key?.startsWith('group:') ? key.slice(6) : null);
  const id = $derived(key && !group ? key : null);
  const item = $derived(screen.item(id));

  let read = $state.raw<{ of: string; c: Conversation | null } | null>(null);
  let digest = $state.raw<{ of: string; view: MailFolderView } | null>(null);
  let turn = 0;

  async function ask(of: string) {
    const mine = ++turn;
    try {
      const c = await conversation(host.query, of);
      if (mine === turn) read = { of, c };
    } catch {
      if (mine === turn) read = { of, c: null };
    }
  }
  // Read again as anything changes. Looking here is not opening: nothing is marked read.
  $effect(() => {
    const of = id;
    screen.data;
    if (of) untrack(() => void ask(of));
  });
  const folder = $derived(group?.split('/')[0] ?? null);
  $effect(() => {
    const of = folder;
    screen.data;
    if (!of) return;
    untrack(() => {
      void (host.query('folder', { id: of }) as Promise<MailFolderView>)
        .then((view) => (digest = { of, view }))
        .catch(() => (digest = null));
    });
  });

  const c = $derived(read && read.of === id ? read.c : null);
  const reads = $derived((screen.data.overview?.reading.state ?? 'on') === 'on');
  const about = $derived(id ? aboutOf(id, item, c, reads) : null);
  $effect(() => {
    if (about?.asking.state !== 'busy') return;
    const timer = setInterval(() => id && void ask(id), 1000);
    return () => clearInterval(timer);
  });

  const name = $derived(item?.who ?? c?.record?.who ?? '');
  const address = $derived(c?.messages.filter((m) => !m.mine).at(-1)?.from.address ?? c?.record?.sender ?? '');
  /** The other mail of a thing, or else of the same sender, each by its headline. */
  let thread = $state.raw<{ of: string; rows: Other[] }>({ of: '', rows: [] });
  type Other = { id: string; headline: string; who: string; at: string };
  const parts = $derived(c?.thing?.conversations ?? []);
  $effect(() => {
    const of = id;
    const ids = parts.length > 1 ? parts.slice(-3).reverse() : [];
    if (!of || !ids.length) return;
    untrack(() => {
      void Promise.all(ids.map((part) => conversation(host.query, part)))
        .then((found) => {
          const rows = found.map((x) => ({
            id: x.id,
            headline: x.record?.headline || x.subject,
            who: x.record?.who ?? x.messages.at(-1)?.from.name ?? '',
            at: x.messages.at(-1)?.at ?? '',
          }));
          thread = { of, rows };
        })
        .catch(() => {});
    });
  });
  const ofThing = $derived(parts.length > 1);
  const others = $derived<Other[]>(
    ofThing
      ? thread.of === id
        ? thread.rows
        : []
      : allItems(screen.data)
          .filter((x) => x.id !== id && x.who === name)
          .sort((a, b) => b.at.localeCompare(a.at))
          .slice(0, 3),
  );

  const info = $derived(screen.data.overview?.folders.find((f) => f.id === folder));
  const section = $derived(info?.sections.find((s) => s.id === group));
  const inFolder = $derived<Item[]>(
    digest && digest.of === folder
      ? digest.view.sections
          .filter((s) => !section || s.id === section.id)
          .flatMap((s) => s.items)
          .sort((a, b) => b.at.localeCompare(a.at))
      : [],
  );
  const lines = $derived(
    !info
      ? []
      : section
        ? [mails(section.count)]
        : [mails(info.count), info.fresh ? `${info.fresh} new` : '', allItems(screen.data).find((i) => i.place?.startsWith(info.id) && i.need)?.need?.say ?? info.line].filter(Boolean),
  );
</script>

<aside class="f-panel summary" aria-label="Summary">
  <Offer {screen} />
  {#if about && (item || c)}
    <div class="f-pscroll" data-scroller>
      <div class="f-s">
        <header class="f-swho">
          <Face who={name} domain={item?.domain ?? ''} person={!!item?.person} size={40} {host} />
          <div><b>{name}</b><small>{address}</small></div>
        </header>
        {#if about.big && item}
          <Big {screen} {item} needs={!!about.need} />
        {:else}
          <h2 class="f-subj">{about.headline}</h2>
        {/if}
        <div class="f-sum">
          {#if about.need && !about.big}
            <span class="f-due {dueTone({ need: about.need, place: item?.place }, host.now.date)}"><b>Needs you</b> · {about.need.say}</span>
          {/if}
          {#if about.begins}
            <p class="f-aside">AI is not reading, so there is no summary. The mail begins:</p>
            <p class="f-excerpt">{about.begins}</p>
          {:else if about.summary}
            <p>{about.summary}</p>
          {:else if !about.big && about.detail && about.detail !== about.headline}
            <p>{about.detail}</p>
          {/if}
          {#if about.withheld}<p class="f-aside">{about.withheld}</p>{/if}
          {#if c?.record?.unreadable}
            <p class="f-aside">AI could not read this mail.</p>
            <button type="button" class="f-verb" disabled={host.off || !reads} onclick={() => readAgain(about.id)}>Read again</button>
          {/if}
        </div>
        {#if about.facts.length}
          <dl class="f-facts">
            {#each about.facts as [label, value], i (i)}<div><dt>{label}</dt><dd>{value}</dd></div>{/each}
          </dl>
        {/if}
        {#if about.steps.length}
          <ol class="f-vsteps {about.tone}" aria-label="{about.headline}: {about.state}">
            {#each about.steps as step, i (i)}
              <li class:done={step.done} class:now={!step.done && i === about.steps.findIndex((s) => !s.done) && about.tone !== 'bad'}><i></i><b>{step.name}</b><span>{stepDay(step.at)}</span></li>
            {/each}
          </ol>
        {/if}
        <Record {screen} {about} />
        {#if about.questions.length && screen.dropping !== about.id}
          <div class="f-sugg"><Questions {screen} id={about.id} questions={about.questions} /></div>
        {/if}
        {#if others.length}
          <h4 class="f-cap">{ofThing ? 'Mail about this' : `Also from ${name}`}</h4>
          <div class="f-newest">
            {#each others as other (other.id)}
              <button type="button" onclick={() => screen.show(ofThing ? about.id : other.id)}>
                <Face who={other.who} domain={item?.domain ?? ''} person={!!item?.person} size={24} {host} />
                <span><b>{other.headline}</b><small>{other.who}</small></span>
                <time>{rowWhen(other.at, host.now.date)}</time>
              </button>
            {/each}
          </div>
        {/if}
      </div>
    </div>
    <footer class="f-sfoot">
      {#if screen.dropping === about.id}
        <Why {host} drop={(why) => screen.drop(about.id, why)} cancel={() => (screen.dropping = null)} />
      {:else}
        <div class="f-sacts">
          <Decide {screen} {about} />
          <span class="f-gap"></span>
          <button type="button" class="f-verb" title="Open (Return)" onclick={() => screen.show(about.id)}>Open</button>
          {#if !about.decide && c?.inInbox && !screen.stays(about.id)}<button type="button" class="f-verb" disabled={host.off} onclick={() => screen.archive([about.id])}>Archive</button>{/if}
        </div>
        <Ask {screen} id={about.id} />
      {/if}
    </footer>
  {:else if group && info}
    <div class="f-pscroll" data-scroller>
      <div class="f-s">
        <header class="f-swho">
          <span class="f-hicon big"><Icon name={section ? 'tag' : folderIcon(info.icon)} /></span>
          <div><b>{section ? `${info.name}, ${section.name.toLowerCase()}` : info.name}</b><small>{section?.about || info.about}</small></div>
        </header>
        <ul class="f-digestlist">{#each lines as line, i (i)}<li>{line}</li>{/each}</ul>
        {#if inFolder.length}
          <h4 class="f-cap">Newest</h4>
          <div class="f-newest">
            {#each inFolder.slice(0, 3) as newest (newest.id)}
              <button type="button" onclick={() => screen.show(newest.id)}>
                <Face who={newest.who} domain={newest.domain} person={newest.person} size={24} {host} />
                <span><b class:unread={newest.unread}>{newest.headline}</b><small>{newest.who}</small></span>
                <time>{rowWhen(newest.at, host.now.date)}</time>
              </button>
            {/each}
          </div>
        {/if}
      </div>
    </div>
    {#if !section}
      <footer class="f-sfoot"><div class="f-sacts"><button type="button" class="f-verb" onclick={() => screen.go(`folder:${info.id}`)}>Open {info.name}</button></div></footer>
    {/if}
  {:else}
    <p class="f-none">{id && !read ? 'Loading' : 'Nothing is selected.'}</p>
  {/if}
</aside>

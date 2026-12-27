<!-- The open mail, in the panel's place: what it is about, the mail itself, and the reply. -->
<script lang="ts">
  import { tick, untrack } from 'svelte';
  import Icon from '../../lib/design/Icon.svelte';
  import { openLink } from '../../lib/client/open-link';
  import { haptic } from '../../shell/host';
  import type { Action } from '../../lib/modules/types';
  import Ask from './Ask.svelte';
  import { aboutOf } from './about';
  import { acts, type Conversation } from './adapter';
  import Big from './Big.svelte';
  import Decide from './Decide.svelte';
  import Face from './Face.svelte';
  import { dueTone, longWhen, stepDay } from './format';
  import Offer from './Offer.svelte';
  import Questions from './Questions.svelte';
  import Record from './Record.svelte';
  import type { Screen } from './view.svelte';
  import Why from './Why.svelte';
  import { nameOf } from './words';

  let { screen, id, beside }: { screen: Screen; id: string; beside: boolean } = $props();
  const host = $derived(screen.host);
  const shown = $derived(host.item(id, () => screen.leaving()));
  const read = $derived(shown.read);
  const view = $derived(shown.view);
  const c = $derived((read.value ?? null) as Conversation | null);
  const item = $derived(screen.item(id));
  const reads = $derived((screen.data.overview?.reading.state ?? 'on') === 'on');
  const about = $derived(aboutOf(id, item, c, reads));
  const other = $derived(c?.messages.filter((m) => !m.mine).at(-1) ?? c?.messages.at(-1));
  const who = $derived(other ? (other.mine ? 'You' : nameOf(other.from)) : (item?.who ?? ''));
  const to = $derived(
    other
      ? `to ${[...other.to, ...other.cc].map((p) => (p.address === screen.data.mailbox?.address ? 'me' : nameOf(p))).join(', ')}`
      : '',
  );
  const person = $derived(!!other?.mine || !!item?.person);
  /** The newest mail's sender stands in the head already. */
  const headless = $derived(!!other && !other.mine && c?.messages.at(-1)?.id === other.id);
  const up = $derived(screen.neighbour(-1));
  const down = $derived(screen.neighbour(1));
  const missing = $derived(read.state === 'missing');
  const inInbox = $derived(c?.inInbox ?? true);
  // Nothing here has gone: it can only be sent, edited or discarded.
  const unsent = $derived(c ? !c.messages.some((m) => m.delivery.state === 'sent') : screen.unsentOnly(id));
  const acting = $derived(view?.actions.filter((a) => a.label === 'Reply' || a.label === 'Send reply') ?? []);

  // Read with the mails either side, which are not marked read by it.
  $effect(() => {
    const of = id;
    const around = [up, down].filter((x): x is string => !!x);
    host.covered;
    untrack(() => host.want(of, around));
  });

  let scroller = $state<HTMLElement>();
  let panel = $state<HTMLElement>();
  // Another mail starts at its top, with the focus in it, so that keys are its own.
  $effect(() => {
    void id;
    if (scroller) scroller.scrollTop = 0;
    untrack(() => {
      if (!panel?.contains(document.activeElement)) panel?.focus({ preventScroll: true });
    });
  });
  // Why something was refused is brought into view.
  $effect(() => {
    if (!shown.host.problem) return;
    void tick().then(() => scroller?.querySelector('[data-problem]')?.scrollIntoView({ block: 'nearest' }));
  });

  function readAgain() {
    const { name, input } = acts.readAgain(id);
    void host.act(name, input);
  }
  async function run(action: Action) {
    shown.run(action);
  }
  // Asked to reply from a row or a key: the box comes up once the mail is here.
  $effect(() => {
    if (screen.replying !== id || !c) return;
    untrack(() => {
      screen.replying = null;
      // What did not go is looked at first, not written over.
      if (c.messages.some((m) => m.delivery.state === 'failed')) return;
      const reply = view?.actions.find((a) => a.label === 'Reply');
      if (reply) void run(reply);
      else void tick().then(() => document.getElementById(`reply-${id}`)?.focus());
    });
  });

  // A sideways swipe on a phone turns to the next or the one before. Only a clearly level move
  // counts: every move up or down stays the page's own.
  let from: { x: number; y: number; axis: 'x' | 'y' | null; by: number } | null = null;
  function touched(e: TouchEvent) {
    const own = (e.composedPath()[0] as HTMLElement).closest?.('input, textarea, [data-pan]');
    const designed = e.composedPath().some((x) => x instanceof HTMLElement && x.matches('[data-shadow], .draft'));
    const at = e.touches[0];
    from = !host.phone || e.touches.length > 1 || own || designed || !at ? null : { x: at.clientX, y: at.clientY, axis: null, by: 0 };
    if (scroller) scroller.style.transform = '';
  }
  function slid(e: TouchEvent) {
    const at = e.touches[0];
    if (!from || !at || e.touches.length > 1) return lifted(false);
    from.by = at.clientX - from.x;
    const down = Math.abs(at.clientY - from.y);
    if (!from.axis && Math.abs(from.by) + down > 12) from.axis = Math.abs(from.by) > down * 2 ? 'x' : 'y';
    if (from.axis === 'x' && scroller) scroller.style.transform = `translateX(${from.by / 2}px)`;
  }
  function lifted(may = true) {
    const was = from;
    from = null;
    if (scroller) scroller.style.transform = '';
    if (!may || was?.axis !== 'x' || Math.abs(was.by) <= 80) return;
    const to = was.by < 0 ? down : up;
    if (!to) return;
    haptic('tick');
    screen.show(to);
  }

  function menu(event: MouseEvent) {
    const gmail = c?.gmailUrl;
    screen.menu(event.currentTarget as Element, [
      ...(host.off
        ? []
        : [
            ...(host.phone
              ? [
                  { label: 'Move', run: () => screen.move([id]) },
                  { label: starred ? 'Remove star' : 'Star', run: () => void screen.change(acts.star([id], !starred), [id]) },
                ]
              : []),
            ...(inInbox && screen.stays(id) ? [{ label: 'Archive', run: () => screen.archive([id]) }] : []),
            { label: 'Mark unread', run: () => screen.markUnread([id]) },
            ...(host.phone ? [] : [{ label: 'Trash', run: () => screen.trash([id]) }]),
          ]),
      ...(gmail ? [{ label: 'Open in Gmail', run: () => openLink(gmail) }] : []),
    ]);
  }
  const starred = $derived(!!item?.starred);
</script>

<section class="f-panel reader" class:wide={screen.wide} aria-label="Open mail" tabindex="-1" bind:this={panel}>
  <header class="f-bar" data-tauri-drag-region="deep">
    <button type="button" class="ibtn" aria-label={host.phone ? 'Back' : 'Close'} title="Close (Esc)" onclick={() => screen.close()}><Icon name={host.phone ? 'back' : 'close'} /></button>
    <button type="button" class="ibtn" class:sr={host.phone} aria-label="Previous" title="Previous (K)" disabled={!up} onclick={() => up && screen.show(up)}><Icon name="up" /></button>
    <button type="button" class="ibtn" class:sr={host.phone} aria-label="Next" title="Next (J)" disabled={!down} onclick={() => down && screen.show(down)}><Icon name="down" /></button>
    {#if beside}
      <button type="button" class="ibtn" aria-label={screen.wide ? 'Show the list' : 'Fill the space'} title={screen.wide ? 'Show the list' : 'Fill the space'} onclick={() => (screen.wide = !screen.wide)}><Icon name={screen.wide ? 'shrink' : 'expand'} /></button>
    {/if}
    <span class="f-gap"></span>
    {#if !missing && !unsent}
      {#if inInbox}
        {#if !screen.stays(id)}
          <button type="button" class="ibtn" aria-label="Archive" title="Archive (E)" disabled={host.off} onclick={() => screen.archive([id])}><Icon name="archive" /></button>
        {/if}
      {:else}
        <button type="button" class="ibtn" aria-label="Move to inbox" title="Move to inbox" disabled={host.off} onclick={() => screen.toInbox([id])}><Icon name="inbox" /></button>
      {/if}
      {#if host.phone}
        <button type="button" class="ibtn" aria-label="Trash" title="Trash" disabled={host.off} onclick={() => screen.trash([id])}><Icon name="trash" /></button>
      {:else}
      <button type="button" class="ibtn" aria-label="Move" title="Move (V)" disabled={host.off} onclick={() => screen.move([id])}><Icon name="folder" /></button>
      <button type="button" class="ibtn" aria-label={starred ? 'Remove star' : 'Star'} title={starred ? 'Remove star (S)' : 'Star (S)'} aria-pressed={starred} disabled={host.off} onclick={() => void screen.change(acts.star([id], !starred), [id])}><Icon name="star" /></button>
      {/if}
      <button type="button" class="ibtn" aria-label="More actions" title="More actions" onclick={menu}><Icon name="more" /></button>
    {/if}
  </header>
  <Offer {screen} />
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="f-pscroll" bind:this={scroller} data-scroller ontouchstart={touched} ontouchmove={slid} ontouchend={() => lifted()} ontouchcancel={() => lifted(false)}>
    <div class="f-read" class:one={c?.messages.length === 1} class:headless>
      <h2>{c ? c.subject || '(no subject)' : item?.headline || 'Mail'}</h2>
      {#if who}
        <div class="f-by">
          <Face {who} domain={item?.domain ?? ''} {person} size={host.phone ? 36 : 28} {host} />
          <div>
            <span><b>{who}</b><small>{other && !other.mine ? other.from.address : ''}</small></span>
            <small>{to}{#if c && c.messages.length > 1}{' · '}{c.messages.length} mails{/if}</small>
          </div>
          {#if other}<time datetime={other.at}>{longWhen(other.at, host.now.date)}</time>{/if}
        </div>
      {/if}
      {#if !missing && c && (about.any || screen.data.overview?.sorting.on)}
        <section class="f-strip" aria-label="About this">
          {#if about.any || about.begins || c.record?.unreadable}
          <div class="f-top" class:solo={!about.big}>
            {#if about.big && item}<Big {screen} {item} needs={!!about.need} />{/if}
            <div class="f-sum">
              {#if about.need && !about.big}
                <span class="f-due {dueTone({ need: about.need, place: item?.place }, host.now.date)}"><b>Needs you</b> · {about.need.say}</span>
              {/if}
              {#if about.begins}
                <p class="f-aside">AI is not reading, so there is no summary.</p>
              {:else if about.summary}
                <p>{about.summary}</p>
              {/if}
              {#if about.withheld}<p class="f-aside">{about.withheld}</p>{/if}
              {#if c.record?.unreadable}
                <p class="f-aside">AI could not read this mail.</p>
                <button type="button" class="f-verb" disabled={host.off || !reads} onclick={readAgain}>Read again</button>
              {/if}
              {#if about.facts.length}
                <dl class="f-facts">
                  {#each about.facts.slice(0, about.steps.length ? 2 : 3) as [label, value], i (i)}<div><dt>{label}</dt><dd>{value}</dd></div>{/each}
                </dl>
              {/if}
            </div>
          </div>
          {/if}
          {#if about.steps.length}
            <ol class="f-steps {about.tone}" aria-label="{about.headline}: {about.state}">
              {#each about.steps as step, i (i)}
                <li class:done={step.done} class:now={!step.done && i === about.steps.findIndex((s) => !s.done) && about.tone !== 'bad'}><b>{step.name}</b><span>{stepDay(step.at)}</span></li>
              {/each}
            </ol>
          {/if}
          <Record {screen} {about} />
          {#if screen.dropping === id}
            <Why {host} drop={(why) => screen.drop(id, why)} cancel={() => (screen.dropping = null)} />
          {:else}
            <div class="f-askbox">
              <Ask {screen} {id} />
              {#if about.decide}
                <span class="f-acts"><Decide {screen} {about} solid={!view?.body.props.reply} /></span>
              {/if}
              {#if about.questions.length}
                <div class="f-ideas"><Questions {screen} {id} questions={about.questions} /></div>
              {/if}
            </div>
          {/if}
        </section>
      {/if}
      {#if view}
        {@const Body = view.body.component}
        {#key id}<div class="f-mail"><Body {...view.body.props} host={shown.host} /></div>{/key}
      {/if}
    </div>
  </div>
  {#if (acting.length || view?.note || host.off) && !missing}
    {@const lone = acting.length === 1 && acting[0]!.label === 'Reply' && !view?.note && !host.off}
    <footer class="f-foot" class:lone>
      {#if host.offReason}<span class="f-note">{host.offReason}</span>
      {:else if view?.note}<span class="f-note">{view.note}</span>{/if}
      {#each acting as action (action.label)}
        <button type="button" class="btn" class:primary={action.label === 'Send reply'} data-main={action.main || undefined} data-sends={action.label === 'Send reply' || undefined} disabled={host.off && !!action.act} onclick={() => void run(action)}>
          {#if action.label === 'Reply'}<Icon name="reply" />{/if}{action.label}
          {#if action.label === 'Reply' && shown.host.keyHints}<kbd aria-hidden="true">R</kbd>{/if}
        </button>
      {/each}
    </footer>
  {/if}
</section>

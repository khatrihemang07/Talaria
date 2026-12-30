<!-- A resume: the page large, and beside it what can be done and what was made of the job. -->
<script lang="ts">
  import { onDestroy, tick, untrack } from 'svelte';
  import Icon from '../../lib/design/Icon.svelte';
  import type { BodyHost, ItemRead } from '../../lib/modules/types';
  import { useApp } from '../../shell/store.svelte';
  import { grow } from '../../shell/grow';
  import { acts, NEW_TAILOR, OPEN, type PageRead, readFile, saveKey, tailorKey } from './adapter';
  import { inSight } from './inline';
  import { changer } from './change.svelte';
  import Drawing from './Drawing.svelte';
  import Rich from './Rich.svelte';
  import { savePdf } from './save';
  import State from './State.svelte';
  import { MET, plain } from './words';

  let { read, host }: { read: ItemRead<PageRead>; host: BodyHost } = $props();
  const app = useApp();
  const changing = changer(app);
  const using = changer(app);
  const striking = changer(app);
  const removing = changer(app);

  const got = $derived(read.state === 'missing' ? undefined : read.value);
  const page = $derived(got?.page);
  const drawing = $derived(got?.drawing);
  const change = $derived(page?.change);
  const sayKey = $derived(`resume:say:${page?.id}`);
  const say = $derived(host.draft(sayKey) ?? '');
  const must = $derived(page?.wants.filter((w) => w.must) ?? []);
  const nice = $derived(page?.wants.filter((w) => !w.must) ?? []);

  /**
   * The four rows a page being made goes through, the same from start to end so that nothing
   * moves. What the engine names beside them is part of the writing.
   */
  const makingSteps = $derived.by(() => {
    const note = page?.note || 'Waiting';
    const rows = [page?.posting ? 'Reading what the job wants' : 'Thinking about the role', 'Deciding what to argue', 'Writing', 'Someone new to it is reading it'];
    const reviewing = note === rows[3] || /^(Rewriting|Checking) /.test(note);
    const at = note === 'Waiting' || note === rows[0] ? 0 : note === rows[1] ? 1 : reviewing ? 3 : 2;
    return rows.map((label, i) => ({
      label: i === at ? note : label,
      done: i < at,
      now: i === at,
    }));
  });

  const saving = $derived(page ? host.draft(saveKey(page.id)) : undefined);
  $effect(() => {
    if (saving !== 'asked' || !page) return;
    const id = page.id;
    untrack(async () => {
      const key = saveKey(id);
      const { query } = host.module();
      host.setDraft(key, 'busy');
      try {
        host.notify(await savePdf(await readFile(query, id)));
      } catch (error) {
        host.notify(error instanceof Error ? error.message : 'The file could not be saved.');
      }
      host.setDraft(key, undefined);
    });
  });

  // Made again from far down, its progress would be out of sight.
  let root = $state<HTMLElement>();
  const making = $derived(page?.state === 'making');
  $effect(() => {
    if (making) void tick().then(() => root?.scrollIntoView({ block: 'start' }));
  });
  onDestroy(() => host.setDraft(OPEN, undefined));

  /** Where to go once a change is decided: its field, or for a finger the form without keys. */
  const onward = () =>
    root?.querySelector<HTMLElement>(
      document.documentElement.dataset.touched ? '.r-say' : '#resume-say',
    );
  const decide = (act: { name: string; input: unknown }) => changing.run(act, onward);

  async function tell(event?: SubmitEvent) {
    event?.preventDefault();
    if (!page || !say.trim()) return;
    // The field goes while there is a change to decide on, so the focus goes to the change.
    const asked = () => root?.querySelector<HTMLElement>('.r-change');
    if (await changing.run(acts.changeSay(page.id, say.trim()), asked))
      host.setDraft(sayKey, undefined);
  }
  /** The tailoring form with this posting in it, to say more and ask anew. */
  function reword() {
    if (!page) return;
    host.setDraft(tailorKey('company'), page.company || undefined);
    host.setDraft(tailorKey('title'), page.name || undefined);
    host.setDraft(tailorKey('posting'), page.posting || undefined);
    app.modal.open({ module: 'resume', id: NEW_TAILOR });
  }
  const ICON = { shown: 'check', stretched: 'near', gap: 'alert' } as const;
</script>

{#snippet wants(list: NonNullable<typeof page>['wants'], label: string)}
  {#if list.length}
    <h4 class="label">{label}</h4>
    <ul class="r-wants" aria-label={label}>
      {#each list as want, i (i)}
        <li class={want.met}>
          <Icon name={ICON[want.met]} />
          <span class="grow">{want.text}</span>
          <span class="r-met">{MET[want.met]}</span>
        </li>
      {/each}
    </ul>
  {/if}
{/snippet}

{#if !got || !page}
  <State {read} gone="That resume is no longer here." />
{:else}
  <div class="r-page" bind:this={root}>
    <div class="r-main">
      {#if page.state === 'making'}
        <div class="r-making" role="status" aria-label="Progress">
          <b>Making your resume</b>
          <ol>
            {#each makingSteps as step, i (i)}
              <li class={step.done ? 'done' : step.now ? 'now' : 'later'}>
                <span class="r-mark" aria-hidden="true">{#if step.done}<Icon name="check" />{:else if step.now}<span class="spin"></span>{/if}</span>
                {step.label}
              </li>
            {/each}
          </ol>
          <p class="sub">It takes a few minutes. You can close this meanwhile.</p>
        </div>
      {:else if page.state === 'failed'}
        <div class="r-making" role="alert">
          <b>This resume could not be made</b>
          <p>{page.note}</p>
          {#if page.posting}<div class="actions"><button type="button" class="btn" onclick={reword}>Change the posting</button></div>{/if}
        </div>
      {:else if page.note}
        <p class="err" role="alert">{page.note}</p>
      {/if}
      {#if page.stale && page.state === 'ready'}
        <p class="r-suggested" role="status">Your work changed since this was made. Make it again to take that in.</p>
      {/if}
      {#if change && !change.working && !change.failed}
        <p class="sub">The page is shown as it would be with the change.</p>
      {/if}
      {#if drawing}
        <Drawing {page} {drawing} {host} />
      {:else if page.state === 'making'}
        <div class="r-blank" aria-hidden="true"><i></i><i></i><i></i><i></i><i></i><i></i><i></i></div>
      {/if}
    </div>

    <div class="r-side">
      {#if change}
        <section class="r-change" tabindex="-1" data-heading aria-label="Change to decide on">
          <p><span class="label">You asked</span>{change.asked}</p>
          {#if change.working}
            <p class="sub" role="status"><span class="spin" aria-hidden="true"></span> Writing the change</p>
          {:else if change.failed}
            <p class="err" role="alert">{change.failed}</p>
            <div class="actions">
              <button type="button" class="btn primary" disabled={changing.off} onclick={() => changing.run(acts.changeSay(page.id, change.asked), onward)}>Try again</button>
              <button type="button" class="btn" disabled={changing.off} onclick={() => decide(acts.changeDrop(page.id))}>Drop it</button>
            </div>
          {:else}
            {#if change.note}<p class="sub" role="status">{change.note}</p>{/if}
            {#each change.lines as line, i (i)}
              <div class="r-diff">
                {#if line.was !== line.now && plain(line.was) === plain(line.now)}<p class="sub">Only the bold words change.</p>{/if}
                {#if line.was}<p class="was"><span class="label">{line.now ? 'Now' : 'Taken out'}</span><del><Rich text={line.was} /></del></p>{/if}
                {#if line.now}<p><span class="label">{line.was ? 'Would be' : 'Added'}</span><ins><Rich text={line.now} /></ins></p>{/if}
              </div>
            {/each}
            <div class="actions">
              <button type="button" class="btn primary" disabled={changing.off} onclick={() => decide(acts.changeKeep(page.id))}>Keep</button>
              <button type="button" class="btn" disabled={changing.off} onclick={() => decide(acts.changeDrop(page.id))}>Drop</button>
            </div>
          {/if}
          {#if changing.refused}<p class="err" role="alert">{changing.refused}</p>{/if}
        </section>
      {:else if page.state === 'ready'}
        <form class="r-say r-inline" tabindex="-1" onsubmit={tell} {@attach inSight}>
          <label class="label" for="resume-say">Say what to change</label>
          <textarea class="field" id="resume-say" rows="2" placeholder="Shorter summary, or lead with the payments work" value={say} use:grow={say} oninput={(e) => host.setDraft(sayKey, e.currentTarget.value || undefined)} onkeydown={(e) => { if (e.key === 'Enter' && (e.metaKey || e.ctrlKey)) { e.preventDefault(); void tell(); } }}></textarea>
          <div class="actions">
            <button type="submit" class="btn" disabled={changing.off || !say.trim()}>Change</button>
            <span class="sub">Or press a line to edit it.</span>
          </div>
          {#if changing.refused}<p class="err" role="alert">{changing.refused}</p>{/if}
        </form>
      {/if}
      {#if saving === 'busy'}
        <p class="sub" role="status"><span class="spin" aria-hidden="true"></span> Saving the PDF</p>
      {/if}

      {#if page.wants.length}
        <section aria-label="What they want">
          <h3>What they want</h3>
          {@render wants(must, 'Asked for')}
          {@render wants(nice, 'Nice to have')}
        </section>
      {/if}

      {#if page.stretched.length}
        <section aria-label="Stretched skills">
          <h3>Stretched skills</h3>
          <p class="sub">Listed because they are close to what you have. Never shown as work you did.</p>
          {#each page.stretched as skill (skill.name)}
            <div class="set">
              <div class="l">
                <b class:struck={skill.struck}>{skill.name}</b>
                <small>{skill.struck ? 'Struck. It is off your pages.' : skill.why}</small>
              </div>
              <button type="button" class="btn plain" aria-label="{skill.struck ? 'Allow' : 'Strike'} {skill.name}" disabled={striking.off} onclick={() => striking.run(acts.skillStrike(skill.name, !skill.struck))}>{skill.struck ? 'Allow' : 'Strike'}</button>
            </div>
          {/each}
          {#if striking.refused}<p class="err" role="alert">{striking.refused}</p>{/if}
        </section>
      {/if}

      {#if page.remarks.length}
        <section aria-label="What a recruiter may miss">
          <h3>What a recruiter may miss</h3>
          <ul class="r-remarks">
            {#each page.remarks as remark, i (i)}<li>{remark}</li>{/each}
          </ul>
        </section>
      {/if}

      {#if page.spare.length}
        <details class="fold">
          <summary>Lines that did not fit</summary>
          {#each page.spare as line (line.id)}
            <div class="set">
              <div class="l"><p><Rich text={line.text} /></p><small>{line.under}</small></div>
              <button type="button" class="btn plain" aria-label="Use: {line.text.replaceAll('**', '')}" disabled={using.off || !!change || page.state !== 'ready'} onclick={() => using.run(acts.lineUse(page.id, line.id, null))}>Use</button>
            </div>
          {/each}
          {#if using.refused}<p class="err" role="alert">{using.refused}</p>{/if}
        </details>
      {/if}

      {#if page.posting}
        <details class="fold">
          <summary>The posting</summary>
          <p class="sel posting">{page.posting}</p>
        </details>
      {/if}

      <div class="actions more-actions">
        <button type="button" class="btn plain r-danger" disabled={host.off || removing.off} onclick={() => host.run({ label: 'Remove', act: () => acts.pageRemove(page.id) })}>Remove resume</button>
      </div>
    </div>
  </div>
{/if}

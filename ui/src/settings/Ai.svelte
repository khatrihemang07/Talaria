<script lang="ts">
  import { onMount, tick } from 'svelte';
  import type { AiChoice, AiConnection, AiTool } from '../lib/client/bindings';
  import Icon from '../lib/design/Icon.svelte';
  import { TOOL_NAMES } from '../shell/ai.svelte';
  import { SETTING } from '../shell/setting-names';
  import { useApp } from '../shell/store.svelte';
  import { counted } from '../shell/words';
  import AiConnectionCard from './AiConnectionCard.svelte';
  import AiForm from './AiForm.svelte';
  import AiUsage from './AiUsage.svelte';
  import LinkRow from './LinkRow.svelte';
  import Row from './Row.svelte';
  import { useSaved } from './saved.svelte';

  let { sub }: { sub: string | null } = $props();
  const app = useApp();
  const ai = app.ai;
  const saved = useSaved();
  const view = $derived(ai.view);
  const engine = $derived(app.isCompanion ? app.engineName : 'this Mac');
  const connections = $derived(view?.connections ?? []);
  const byDefault = $derived(connections.find((c) => c.isDefault));
  const usage = $derived.by(() => {
    if (!ai.usage) return ai.usageFailed || 'Reading usage';
    const count = ai.usage.total.requests;
    if (ai.period === 'all') return count ? `${counted(count, 'request')} in all` : 'No requests yet';
    return count ? `${counted(count, 'request')} this month` : 'No requests this month';
  });
  const MARKED_FOR = 2200;
  let page = $state<HTMLElement>();

  onMount(() => {
    void ai.load().then(async () => {
      // A form left half filled is where the user was.
      if (ai.form && !app.settingsMark) {
        await tick();
        page?.querySelector('[data-ai="form"]')?.scrollIntoView?.({ block: 'start' });
      }
      if (ai.view?.tools && !app.offline && !sub) void ai.look();
    });
  });

  async function focus(which: string) {
    await tick();
    page?.querySelector<HTMLElement>(`[data-ai="${which}"]`)?.focus();
  }

  /** Arriving from search or from a module: show where the setting is. */
  const mark = (name: string) => (group: HTMLElement) => {
    if (app.settingsMark !== name) return;
    group.classList.add('marked');
    group.scrollIntoView({ block: 'center' });
    group.querySelector<HTMLElement>('button, select')?.focus({ preventScroll: true });
    const timer = setTimeout(() => {
      app.settingsMark = null;
    }, MARKED_FOR);
    return () => {
      clearTimeout(timer);
      group.classList.remove('marked');
    };
  };

  async function add(tool: AiTool) {
    const id = await ai.add(tool);
    if (id) await focus(`test-${id}`);
  }
  async function makeDefault(id: string) {
    await ai.makeDefault(id, () => void focus(`test-${id}`));
    await focus(`test-${id}`);
  }
  function open(connection?: AiConnection) {
    ai.open(connection, async () => {
      // The one it replaces may have had the focus, or a question about it.
      await tick();
      page?.querySelector<HTMLElement>('#ai-name')?.focus();
    });
  }
  function remove(connection: AiConnection) {
    ai.remove(connection, () => {
      const next = ai.view?.connections[0];
      void focus(next ? `test-${next.id}` : 'add');
    });
  }
  function cancel() {
    const id = ai.form?.id;
    ai.cancel();
    void focus(id ? `edit-${id}` : 'add');
  }
  const valueOf = (c: AiChoice) => (c.use === 'connection' ? `id:${c.id}` : c.use);
  async function choose(module: string, value: string) {
    const choice: AiChoice =
      value === 'off' || value === 'default'
        ? { use: value }
        : { use: 'connection', id: value.slice('id:'.length) };
    if (await ai.choose(module, choice)) saved.flash(app.nameOf(module));
  }
</script>

<!-- No box of its own, so the groups are spaced as on every other page. -->
<div style="display:contents" bind:this={page}>
  {#if app.offline}<p class="sub" role="status">{app.offlineReason}</p>{/if}
  {#if sub === 'usage'}
    <AiUsage mark={mark(SETTING.usage)} />
  {:else if view}
    {#if ai.offered.length}
      <div class="group">
        <h3>Found on {engine}</h3>
        {#each ai.offered as found (found.tool)}
          {@const name = TOOL_NAMES[found.tool]}
          <Row {name} help={found.signedIn === null ? null : found.signedIn ? 'Signed in' : 'Not signed in'} quiet>
            {#snippet control()}
              <button type="button" class="btn" aria-label="Add {name}" disabled={app.offline} aria-disabled={ai.adding.includes(found.tool) || undefined} onclick={() => add(found.tool)}>Add</button>
            {/snippet}
          </Row>
        {/each}
      </div>
    {:else if view.tools && ai.looking && !ai.found}
      <p class="quiet" role="status">Looking for AI tools</p>
    {/if}
    <div class="group" {@attach mark(SETTING.connections)}>
      <h3>{SETTING.connections}</h3>
      {#each connections as c (c.id)}
        {#if ai.form?.id === c.id}
          <div class="conn" data-ai="form"><AiForm onsaved={(id) => focus(`edit-${id}`)} oncancel={cancel} onremove={() => remove(c)} /></div>
        {:else}
          <AiConnectionCard connection={c} ontest={() => ai.test(c.id)} ondefault={() => makeDefault(c.id)} onedit={() => open(c)} />
        {/if}
      {:else}
        <p class="sub said">Modules can use AI once you add a connection. Talaria works without one.</p>
      {/each}
      <div {@attach mark(SETTING.addConnection)}>
        {#if ai.form && !ai.form.id}
          <div class="conn" data-ai="form"><AiForm onsaved={(id) => focus(`test-${id}`)} oncancel={cancel} /></div>
        {:else}
          <div class="add"><button type="button" class="btn" data-ai="add" disabled={app.offline} onclick={() => open()}><Icon name="plus" />{SETTING.addConnection}</button></div>
        {/if}
      </div>
      {#if view.tools}<p class="sub said">Each module chooses what AI may do. To only write an answer, Claude and Codex get no tools, and Command Code is not used because it can still read your files. With full access, a tool can run commands on {engine} as you.</p>{/if}
    </div>
    {#if view.modules.length}
      <div class="group pm" {@attach mark(SETTING.moduleAi)}>
        <h3>{SETTING.moduleAi}</h3>
        {#each view.modules as m (m.module)}
          {@const name = app.nameOf(m.module)}
          <Row {name} help={app.info(m.module)?.status.state === 'off' ? 'Module is off' : null}>
            {#snippet control()}
              <select class="field" aria-label="AI for {name}" value={valueOf(m.choice)} disabled={app.offline} onchange={(e) => choose(m.module, e.currentTarget.value)}>
                <option value="default">{byDefault ? `Default (${byDefault.name})` : 'Default'}</option>
                {#each connections as c (c.id)}<option value="id:{c.id}">{c.name}</option>{/each}
                <option value="off">Off</option>
              </select>
            {/snippet}
          </Row>
        {/each}
      </div>
    {/if}
    <div class="group">
      <LinkRow to="ai/usage" name={SETTING.usage} summary={usage} />
    </div>
  {:else if ai.failed}
    <p class="quiet">{ai.failed}</p>
  {:else}
    <p class="quiet" role="status">Reading your connections</p>
  {/if}
</div>

<script lang="ts">
  import Icon from '../lib/design/Icon.svelte';
  import Switch from '../lib/design/Switch.svelte';
  import { useApp } from '../shell/store.svelte';
  import PlaceIcon from '../shell/PlaceIcon.svelte';
  import { SETTING } from '../shell/setting-names';
  import { blocked, needsAi, prerequisiteLine } from './modules';

  const app = useApp();
  const open = (id: string) => (app.settingsPane = `module:${id}`);
</script>

<div class="group">
  {#each app.modules as m (m.id)}
    <!-- The button inside is the control; the rest of the row is a pointer shortcut. -->
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
    <div class="set mrow" onclick={(e) => !(e.target as Element).closest('.switch, .need') && open(m.id)}>
      <button type="button" class="mopen">
        <PlaceIcon place={m.id} />
        <span class="l">
          <b>{m.name}</b>
          <small>{m.description}</small>
          <small>{m.status.state === 'failed' ? `Not working: ${m.status.reason}` : prerequisiteLine(m)}</small>
        </span>
      </button>
      <Switch label={m.name} checked={m.status.state !== 'off'} disabled={blocked(m) || app.offline} onchange={(v) => app.setEnabled(m.id, v)} />
      <span class="chev"><Icon name="chevron" /></span>
      {#if needsAi(m)}<span class="need"><button type="button" class="btn" onclick={() => app.openSettings('ai', SETTING.addConnection)}>Set up AI<span class="sr"> for {m.name}</span></button></span>{/if}
    </div>
  {:else}
    <p class="quiet">No modules are installed yet.</p>
  {/each}
</div>

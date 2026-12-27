<!-- Rows of items, each with what can be done to it. -->
<script lang="ts">
  import type { Item } from './adapter';
  import { opens } from './format';
  import { acts } from './adapter';
  import Row, { type Form, type Verb } from './Row.svelte';
  import type { Screen } from './view.svelte';

  let { screen, items, form = 'line' }: { screen: Screen; items: Item[]; form?: Form } = $props();
  const host = $derived(screen.host);
  const sorted = $derived(!!screen.data.overview?.sorting.on);

  function verb(item: Item, as: Form): Verb | null {
    // An application's row says how far it is; what to do is in its panel.
    if (as === 'app' || as === 'order') return null;
    // A parcel is waited for, not done: its door code is what may be needed.
    if (item.place === 'shopping/arriving') {
      const code = host.off ? null : item.code;
      return code
        ? { label: 'Copy door code', code: true, run: () => void screen.copy(code) }
        : null;
    }
    if (item.code && !host.off && (as === 'code' || as === 'todo' || as === 'coming')) {
      const code = item.code;
      return { label: 'Copy', aria: 'Copy code', code: true, run: () => void screen.copy(code) };
    }
    if (item.need && !item.unsent) {
      if (item.place === 'accounts/signins')
        return { label: 'It was me', run: () => screen.done(item.id) };
      if (item.need.why === 'money')
        return { label: 'Mark paid', aria: `Mark paid, ${item.who}`, run: () => screen.done(item.id) };
      if (as === 'bill' || as === 'due') return null;
      // A person or a recruiter waits for words.
      if (item.need.why === 'person' || (item.need.why === 'job' && item.person && !opens(item)))
        return { label: 'Reply', run: () => screen.reply(item.id) };
      if (opens(item)) return { label: 'Open', run: () => screen.show(item.id) };
      return { label: 'Done', run: () => screen.done(item.id) };
    }
    // Nobody could place it: the one thing to do is to say where it goes.
    if (as === 'todo' && sorted && !item.place && !item.unsent)
      return { label: 'Move', run: () => screen.move([item.id]) };
    return null;
  }

  /** One press opens. It only selects where it lands beside the words of a row not selected yet. */
  function press(event: MouseEvent, item: Item) {
    if (event.metaKey || event.ctrlKey || event.shiftKey || (host.phone && screen.picked.length))
      return screen.pick(item.id, event.shiftKey);
    const blank = (event.target as Element).matches('.f-what, .f-two, .f-ohead, .f-otext, .f-osteps');
    if (event.detail > 0 && blank && screen.selected !== item.id && !screen.open && !host.phone)
      return screen.select(item.id);
    screen.show(item.id);
  }
</script>

{#each items as item (item.id)}
  <Row
    {item}
    {form}
    {host}
    today={host.now.date}
    selected={screen.selected === item.id}
    open={screen.open === item.id}
    picked={screen.picked.includes(item.id)}
    selecting={screen.selecting}
    verb={verb(item, form)}
    onpress={(e) => press(e, item)}
    onpick={(e) => screen.pick(item.id, e.shiftKey)}
    ondrag={host.phone || host.off ? undefined : (e) => e.dataTransfer?.setData('text/x-talaria-mail', item.id)}
    tools={{
      archive: ['pay', 'bill', 'due', 'order', 'coming', 'app'].includes(form)
        ? undefined
        : () => screen.archive([item.id]),
      move: () => screen.move([item.id]),
      star: () => void screen.change(acts.star([item.id], !item.starred), [item.id]),
      off: host.off,
    }}
  />
{/each}

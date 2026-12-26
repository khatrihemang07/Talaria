/**
 * A net under the limits on what a mail's design can cost. A mail is noted before its design is
 * drawn and forgotten once two frames have been painted. One still noted when Talaria opens again
 * stopped it: after twice, it is shown as plain text, so that no mail can stop it for good. Once may
 * only be a quit or a reload that came while it was drawing. Nothing is kept but mails' ids.
 */

export const KEY = 'talaria.mail.drawing';
const KEPT = 50;

type Notes = {
  /** Being drawn now. */
  drawing: string[];
  /** Found still noted once. */
  once: string[];
  /** Found twice: shown as plain text. */
  stopped: string[];
};

const ids = (value: unknown) =>
  Array.isArray(value) ? value.filter((x): x is string => typeof x === 'string').slice(-KEPT) : [];

function read(): Notes {
  let found: Partial<Notes> = {};
  try {
    found = JSON.parse(localStorage.getItem(KEY) ?? '{}') ?? {};
  } catch {
    // Unreadable, or no storage at all: nothing is noted.
  }
  return { drawing: ids(found.drawing), once: ids(found.once), stopped: ids(found.stopped) };
}

function change(edit: (notes: Notes) => void) {
  const notes = read();
  edit(notes);
  try {
    localStorage.setItem(KEY, JSON.stringify(notes));
  } catch {
    // Full or refused: the limits stand on their own.
  }
}

const without = (list: string[], id: string) => list.filter((x) => x !== id);
const adding = (list: string[], id: string) => [...without(list, id), id].slice(-KEPT);

/** What was left noted when Talaria last closed. */
export function recover() {
  newest.clear();
  change((notes) => {
    for (const id of notes.drawing) {
      if (notes.once.includes(id)) {
        notes.once = without(notes.once, id);
        notes.stopped = adding(notes.stopped, id);
      } else notes.once = adding(notes.once, id);
    }
    notes.drawing = [];
  });
}

export const stoppedTalaria = (id: string) => read().stopped.includes(id);

/** The newest drawing of each mail: an earlier one that ends late says nothing for it. */
const newest = new Map<string, symbol>();

/** Note a mail before drawing it. Call the answer once it is drawn, or its drawing given up. */
export function drawing(id: string): () => void {
  const mine = Symbol();
  newest.set(id, mine);
  change((notes) => {
    notes.drawing = adding(notes.drawing, id);
  });
  return () => {
    if (newest.get(id) !== mine) return;
    change((notes) => {
      notes.drawing = without(notes.drawing, id);
      notes.once = without(notes.once, id);
    });
  };
}

/** The user asks for the design again. Once more stopping is enough to go back to plain text. */
export function allow(id: string) {
  change((notes) => {
    notes.stopped = without(notes.stopped, id);
    notes.once = adding(notes.once, id);
  });
}

export function forget() {
  try {
    localStorage.removeItem(KEY);
  } catch {
    // Nothing kept, so nothing to forget.
  }
}

/** Long enough after the second frame that a paint still going on has been felt. */
const SETTLED = 500;

/**
 * Run once a paint has really happened: two frames, and then a timer. Painting that stalls holds
 * back the next frame and the timer alike, so until then the mail stays noted.
 */
export function whenPainted(run: () => void) {
  requestAnimationFrame(() => requestAnimationFrame(() => setTimeout(run, SETTLED)));
}

recover();
// Closing in an orderly way is not a mail stopping anything; this cannot run while one has.
window.addEventListener('pagehide', () =>
  change((notes) => {
    notes.drawing = [];
  }),
);

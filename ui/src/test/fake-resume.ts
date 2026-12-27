/** The fake engine's Resume, with invented work. */
import type {
  ResumeAbout,
  ResumeDrawing,
  ResumeEntry,
  ResumeGap,
  ResumeHighlight,
  ResumeKind,
  ResumeLine,
  ResumeOverview,
  ResumePage,
  ResumePageRow,
  ResumeSkills,
  ResumeTelling,
} from '../modules/resume/types';

export const highlight = (
  partial: Partial<ResumeHighlight> & Pick<ResumeHighlight, 'id' | 'title'>,
): ResumeHighlight => ({
  entry: 'e1',
  before: '',
  did: '',
  with: [],
  result: '',
  details: [],
  readsAs: '',
  question: null,
  estimate: null,
  mark: 'none',
  suggestion: null,
  strong: false,
  ...partial,
});

export const entry = (
  partial: Partial<ResumeEntry> & Pick<ResumeEntry, 'id' | 'name'>,
): ResumeEntry => ({
  kind: 'job',
  role: '',
  place: '',
  start: null,
  end: null,
  current: false,
  dates: '',
  link: '',
  repo: null,
  repoRead: null,
  reading: false,
  trouble: null,
  highlights: [],
  ...partial,
});

export function resumeEntries(): ResumeEntry[] {
  return [
    entry({
      id: 'e1',
      name: 'Maplewood',
      role: 'Backend Engineer',
      place: 'Pune',
      start: '2025-08',
      current: true,
      dates: 'Aug 2025 to now',
      highlights: [
        highlight({
          id: 'h1',
          title: 'Invoice import',
          before: 'Invoices were typed in by hand every morning',
          did: 'Wrote an importer that reads supplier files and matches them to orders',
          with: ['Rust', 'PostgreSQL'],
          result: '',
          question: 'How many invoices came in on a usual day?',
          estimate: {
            text: 'about 10 hours of typing saved a day',
            working: '200 invoices a day, 3 minutes each',
            accepted: false,
          },
          readsAs:
            'Built an invoice importer in **Rust** that replaced daily hand entry for supplier orders',
          mark: 'new',
        }),
        highlight({
          id: 'h2',
          title: 'Faster order search',
          before: 'Searching orders took about eight seconds',
          did: 'Added indexes and moved search to its own read copy',
          with: ['PostgreSQL'],
          result: 'Searches now take under a second',
          details: ['About 40 people search all day'],
          readsAs: 'Cut order search from 8 seconds to under 1 for 40 daily users',
          strong: true,
        }),
      ],
    }),
    entry({
      id: 'e2',
      kind: 'project',
      name: 'Orchard',
      role: 'A small app for a community garden',
      start: '2024-11',
      end: '2025-03',
      dates: 'Nov 2024 to Mar 2025',
      link: 'https://example.com/orchard',
      repo: '~/Code/orchard',
      repoRead: '2026-12-20T18:05',
      highlights: [
        highlight({
          id: 'h3',
          entry: 'e2',
          title: 'Plot bookings',
          before: 'Plots were booked on a paper sheet',
          did: 'Built booking with waiting lists and reminders',
          with: ['TypeScript', 'SQLite'],
          result: '60 members book online',
        }),
        highlight({
          id: 'h4',
          entry: 'e2',
          title: 'Offline watering log',
          did: 'Made the watering log work without a signal',
          with: ['Service workers'],
          mark: 'suggested',
        }),
        highlight({
          id: 'h5',
          entry: 'e2',
          title: 'Sign-in',
          did: 'Sign-in by password',
          mark: 'outdated',
          suggestion: 'Sign-in by a link sent in mail, with no passwords kept',
        }),
      ],
    }),
    entry({
      id: 'e3',
      kind: 'education',
      name: 'Riverside Institute of Technology',
      role: 'B.Tech, Computer Science',
      start: '2021-08',
      end: '2025-06',
      dates: 'Aug 2021 to Jun 2025',
    }),
  ];
}

const line = (id: string, under: string, text: string, editable = true): ResumeLine => ({
  id,
  under,
  text,
  entry: editable ? 'e1' : null,
  highlight: editable ? id : null,
  editable,
  pinned: false,
});

const row = (partial: Partial<ResumePageRow> & Pick<ResumePageRow, 'id'>): ResumePageRow => ({
  name: 'Software Engineer',
  company: '',
  state: 'ready',
  note: '',
  at: '2026-12-26T09:12',
  stale: false,
  taken: false,
  ...partial,
});

const sections = () => [
  {
    title: 'Summary',
    lines: [
      line(
        'l0',
        'Summary',
        'Backend engineer who turns slow hand work into **dependable** services',
      ),
    ],
  },
  {
    title: 'Experience',
    lines: [
      line(
        'l1',
        'Maplewood',
        'Built an invoice importer in **Rust** that replaced daily hand entry',
      ),
      line('l2', 'Maplewood', 'Cut order search from 8 seconds to under 1 for 40 daily users'),
    ],
  },
  {
    title: 'Projects',
    lines: [line('l3', 'Orchard', 'Built plot booking used by 60 members of a community garden')],
  },
  {
    title: 'Skills',
    lines: [line('l4', 'Skills', 'Rust, TypeScript, PostgreSQL, SQLite, Java')],
  },
];

export const page = (partial: Partial<ResumePage> & Pick<ResumePage, 'id'>): ResumePage => ({
  ...row(partial),
  sections: sections(),
  spare: [
    line('s1', 'Maplewood', 'Matched supplier files to orders, flagging the ones that differ'),
    line('s2', 'Orchard', 'Added waiting lists and reminders to plot booking'),
  ],
  wants: [
    { text: 'Rust or another systems language', must: true, met: 'shown' },
    { text: 'Java', must: true, met: 'stretched' },
    { text: 'Automated tests', must: true, met: 'gap' },
    { text: 'PostgreSQL', must: false, met: 'shown' },
    { text: 'Kubernetes', must: false, met: 'gap' },
  ],
  stretched: [
    {
      name: 'Java',
      from: 'Rust',
      why: 'Typed, compiled services, as you write in Rust',
      struck: false,
    },
  ],
  remarks: ['Nothing shows work with others, such as reviews or a team.'],
  posting: null,
  change: null,
  ...partial,
});

const wrap = (text: string, most: number) => {
  const rows: string[] = [''];
  for (const word of text.replaceAll('**', '').split(' ')) {
    const next = rows.at(-1) ? `${rows.at(-1)} ${word}` : word;
    if (next.length > most && rows.at(-1)) rows.push(word);
    else rows[rows.length - 1] = next;
  }
  return rows;
};
const safe = (text: string) =>
  text.replaceAll('&', '&amp;').replaceAll('<', '&lt;').replaceAll('>', '&gt;');

/** A page as a picture, with where each line lies. */
export function draw(of: ResumePage, about: ResumeAbout): ResumeDrawing {
  const width = 612;
  const height = 792;
  const out: string[] = [];
  const boxes: ResumeDrawing['boxes'] = [];
  const say = (x: number, y: number, text: string, size: number, weight = 400, fill = 'black') =>
    out.push(
      `<text x="${x}" y="${y}" font-size="${size}" font-weight="${weight}" fill="${fill}">${safe(text)}</text>`,
    );
  say(48, 62, about.name, 24, 700);
  say(48, 80, about.title, 11);
  say(
    48,
    96,
    [about.email, about.phone, about.place, ...about.links].join('   '),
    9,
    400,
    'dimgray',
  );
  let y = 128;
  for (const section of of.sections) {
    say(48, y, section.title.toUpperCase(), 10, 700, 'darkgreen');
    out.push(`<rect x="48" y="${y + 5}" width="516" height="0.8" fill="silver"/>`);
    y += 24;
    let under = '';
    for (const l of section.lines) {
      if (l.under !== section.title && l.under !== under) {
        under = l.under;
        say(48, y, under, 11, 700);
        y += 17;
      }
      const rows = wrap(l.text, 92);
      boxes.push({ line: l.id, x: 46, y: y - 11, w: 520, h: rows.length * 15 + 1 });
      for (const [i, text] of rows.entries()) {
        if (i === 0 && l.under !== section.title) say(50, y, '•', 10);
        say(l.under === section.title ? 48 : 60, y, text, 10.5);
        y += 15;
      }
      y += 3;
    }
    y += 14;
  }
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${width} ${height}" font-family="Helvetica, Arial, sans-serif"><rect width="${width}" height="${height}" fill="white"/>${out.join('')}</svg>`;
  return { svg, width, height, boxes };
}

export type FakeResume = {
  /** Nothing has been told. */
  fresh?: boolean;
  entries?: ResumeEntry[];
  tellings?: ResumeTelling[];
  missing?: string;
  gaps?: ResumeGap[];
  kinds?: ResumeKind[];
  tailored?: ResumePage[];
  /** What the general page has, over the invented one. */
  general?: Partial<ResumePage>;
};

export function fakeResume(options: FakeResume = {}) {
  const fresh = !!options.fresh;
  let entries = structuredClone(options.entries ?? (fresh ? [] : resumeEntries()));
  let tellings: ResumeTelling[] = structuredClone(
    options.tellings ??
      (fresh
        ? []
        : [
            {
              id: 't1',
              at: '2026-12-24T19:40',
              text: 'At Maplewood invoices were typed in by hand every morning. I wrote an importer in Rust that matches them to orders.',
              with: null,
              state: 'done',
              answer: 'Added 1 highlight to Maplewood.',
              undoable: true,
              entries: ['e1'],
            },
          ]),
  );
  let gaps: ResumeGap[] =
    options.gaps ??
    (fresh
      ? []
      : [
          {
            id: 'g1',
            name: 'Automated tests',
            question: 'Have you written tests that run by themselves? What did they catch?',
            jobs: 3,
            of: 5,
          },
        ]);
  const pages = new Map<string, ResumePage>();
  if (!fresh) {
    const general = page({ id: 'p1', ...options.general });
    pages.set(general.id, general);
    for (const p of options.tailored ?? [
      page({
        id: 'p2',
        name: 'Platform Engineer',
        company: 'Fernhill',
        at: '2026-12-25T16:30',
        taken: true,
        posting:
          'We are looking for a platform engineer who writes Rust or Java.\nYou will own our import pipelines.',
      }),
    ]) {
      pages.set(p.id, structuredClone(p));
    }
  }
  let kinds: { id: string; name: string; about: string; page: string | null }[] = (
    options.kinds ?? [
      {
        id: 'k1',
        name: 'Software Engineer',
        about: '',
        page: fresh ? null : ({ id: 'p1' } as ResumePageRow),
      },
      { id: 'k2', name: 'Data Engineer', about: 'Pipelines and warehouses', page: null },
    ]
  ).map((k) => ({ id: k.id, name: k.name, about: k.about, page: k.page?.id ?? null }));
  let about: ResumeAbout = {
    name: 'Sam Carter',
    title: 'Software Engineer',
    place: 'Pune',
    email: 'sam@example.com',
    phone: '+91 90000 00000',
    links: ['github.com/sam-example'],
  };
  let skills: ResumeSkills = {
    skills: fresh
      ? []
      : [
          { name: 'Rust', highlights: 1, told: false },
          { name: 'PostgreSQL', highlights: 2, told: false },
          { name: 'Docker', highlights: 0, told: true },
        ],
    stretched: fresh
      ? []
      : [
          {
            name: 'Java',
            from: 'Rust',
            why: 'Typed, compiled services, as you write in Rust',
            struck: false,
          },
        ],
  };
  let made = 10;

  const rowOf = (p: ResumePage): ResumePageRow => ({
    id: p.id,
    name: p.name,
    company: p.company,
    state: p.state,
    note: p.note,
    at: p.at,
    stale: p.stale,
    taken: p.taken,
  });
  const highlights = () => entries.flatMap((e) => e.highlights);
  const open = (h: ResumeHighlight) =>
    !!h.question ||
    (!!h.estimate && !h.estimate.accepted) ||
    h.mark === 'suggested' ||
    h.mark === 'outdated';

  const overview = (): ResumeOverview => ({
    entries: entries.map((e) => ({
      id: e.id,
      kind: e.kind,
      name: e.name,
      role: e.role,
      dates: e.dates,
      highlights: e.highlights.filter((h) => h.mark !== 'suggested').length,
      open: e.highlights.filter(open).length,
      fresh: e.highlights.some((h) => h.mark === 'new' || h.mark === 'changed'),
    })),
    general: kinds.map((k) => ({
      ...k,
      page: k.page ? rowOf(pages.get(k.page)!) : null,
    })),
    tailored: [...pages.values()]
      .filter((p) => p.company || p.posting)
      .reverse()
      .map(rowOf),
    tailoredThisWeek: [...pages.values()].filter((p) => p.company || p.posting).length,
    adding: gaps,
    missing: options.missing ?? null,
    suggested: highlights().filter((h) => h.mark === 'suggested').length,
    telling: tellings.some((t) => t.state === 'working'),
  });

  const missing = () => ({ code: 'not_found', message: 'That is gone.', details: null });
  const pageOf = (id: string) => {
    const found = pages.get(id);
    if (!found) throw missing();
    return found;
  };

  function query(name: string, input: Record<string, string>): unknown {
    switch (name) {
      case 'overview':
        return overview();
      case 'entry': {
        const found = entries.find((e) => e.id === input.id);
        if (!found) throw missing();
        return structuredClone(found);
      }
      case 'tellings':
        return { tellings: structuredClone(tellings), next: null };
      case 'page':
        return structuredClone(pageOf(input.id!));
      case 'drawing': {
        const p = pageOf(input.id!);
        if (p.state === 'making' && !p.sections.length) throw missing();
        return draw(p, about);
      }
      case 'file':
        pageOf(input.id!);
        return { name: 'Sam Carter - Maplewood.pdf', data: btoa('%PDF-1.4 invented') };
      case 'about':
        return structuredClone(about);
      case 'skills':
        return structuredClone(skills);
      default:
        throw missing();
    }
  }

  const each = (change: (h: ResumeHighlight) => ResumeHighlight | null) => {
    entries = entries.map((e) => ({
      ...e,
      highlights: e.highlights.flatMap((h) => change(h) ?? []),
    }));
  };
  const one = (id: string, change: (h: ResumeHighlight) => Partial<ResumeHighlight>) =>
    each((h) => (h.id === id ? { ...h, ...change(h) } : h));

  /** Each change, with what to say and whether it can be undone. */
  function act(name: string, raw: unknown) {
    // biome-ignore lint/suspicious/noExplicitAny: each action reads its own input.
    const input = raw as any;
    const before = structuredClone({
      entries,
      tellings,
      gaps,
      kinds,
      about,
      skills,
      pages: [...pages],
    });
    let message = '';
    let undoable = true;
    const lineOf = (p: ResumePage) => p.sections.flatMap((s) => s.lines);
    switch (name) {
      case 'tell':
        tellings.push({
          id: `t${++made}`,
          at: '2026-12-26T10:20',
          text: input.text,
          with: input.file?.name ?? input.repo,
          state: 'working',
          answer: '',
          undoable: false,
          entries: [],
        });
        undoable = false;
        break;
      case 'telling_undo':
        tellings = tellings.map((t) =>
          t.id === input.id ? { ...t, state: 'undone', undoable: false } : t,
        );
        message = 'Taken back.';
        break;
      case 'telling_again':
        tellings = tellings.map((t) => (t.id === input.id ? { ...t, state: 'working' } : t));
        break;
      // Not the engine's: a test's way to have something marked.
      case 'highlight_mark':
        one(input.id, () => ({ mark: input.mark, question: null }));
        undoable = false;
        break;
      case 'highlight_seen':
        each((h) =>
          input.ids.includes(h.id) && (h.mark === 'new' || h.mark === 'changed')
            ? { ...h, mark: 'none' }
            : h,
        );
        undoable = false;
        break;
      case 'highlight_save':
        if (input.id) one(input.id, () => input);
        else
          entries
            .find((e) => e.id === input.entry)!
            .highlights.push(highlight({ ...input, id: `h${++made}` }));
        message = 'Highlight saved.';
        break;
      case 'highlight_remove':
        each((h) => (h.id === input.id ? null : h));
        message = 'Highlight removed.';
        break;
      case 'suggestion_keep':
        each((h) =>
          input.ids.includes(h.id)
            ? { ...h, mark: 'none', did: h.suggestion ?? h.did, suggestion: null }
            : h,
        );
        message = 'Kept.';
        break;
      case 'suggestion_drop':
        each((h) =>
          input.ids.includes(h.id)
            ? h.mark === 'suggested'
              ? null
              : { ...h, mark: 'none', suggestion: null }
            : h,
        );
        message = 'Dropped.';
        break;
      case 'question_skip':
        one(input.id, () => ({ question: null }));
        break;
      case 'estimate_accept':
        one(input.id, (h) => ({ estimate: { ...h.estimate!, text: input.text, accepted: true } }));
        message = 'Estimate accepted.';
        break;
      case 'estimate_drop':
        one(input.id, () => ({ estimate: null }));
        break;
      case 'entry_save': {
        const dates = [input.start, input.current ? 'now' : input.end].filter(Boolean).join(' to ');
        if (input.id)
          entries = entries.map((e) => (e.id === input.id ? { ...e, ...input, dates } : e));
        else entries.unshift(entry({ ...input, id: `e${++made}`, dates }));
        message = input.id ? 'Entry saved.' : `${input.name} added.`;
        break;
      }
      case 'entry_remove':
        entries = entries.filter((e) => e.id !== input.id);
        message = 'Entry removed.';
        break;
      case 'entry_update':
        entries = entries.map((e) => (e.id === input.id ? { ...e, reading: true } : e));
        undoable = false;
        break;
      case 'about_save':
        about = input;
        message = 'Saved.';
        break;
      case 'skill_save':
        skills.skills.push({ name: input.name, highlights: 0, told: true });
        message = `${input.name} added.`;
        break;
      case 'skill_remove':
        skills.skills = skills.skills.filter((s) => s.name !== input.name);
        message = `${input.name} removed.`;
        break;
      case 'skill_strike': {
        const strike = <T extends { name: string }>(s: T) =>
          s.name === input.name ? { ...s, struck: input.struck } : s;
        skills.stretched = skills.stretched.map(strike);
        for (const p of pages.values()) p.stretched = p.stretched.map(strike);
        message = input.struck ? 'It is off your pages.' : 'It may be listed again.';
        break;
      }
      case 'kind_save':
        if (input.id) kinds = kinds.map((k) => (k.id === input.id ? { ...k, ...input } : k));
        else kinds.push({ ...input, id: `k${++made}`, page: null });
        message = 'Saved.';
        break;
      case 'kind_remove':
        kinds = kinds.filter((k) => k.id !== input.id);
        message = 'Kind of role removed.';
        break;
      case 'make': {
        const kind = kinds.find((k) => k.id === input.id)!;
        const p = page({
          id: `p${++made}`,
          name: kind.name,
          state: 'making',
          note: 'Reading what such jobs want',
          sections: [],
        });
        pages.set(p.id, p);
        kind.page = p.id;
        undoable = false;
        break;
      }
      case 'tailor': {
        const p = page({
          id: `p${++made}`,
          name: input.title || 'Backend Engineer',
          company: input.company || 'Harbor Co',
          state: 'making',
          note: 'Reading the posting',
          posting: input.posting,
          sections: [],
          wants: [],
          stretched: [],
          remarks: [],
          spare: [],
        });
        pages.set(p.id, p);
        undoable = false;
        break;
      }
      case 'make_again': {
        const p = pageOf(input.id);
        Object.assign(p, { state: 'making', note: 'Writing', stale: false });
        undoable = false;
        break;
      }
      case 'page_remove':
        pages.delete(input.id);
        kinds = kinds.map((k) => (k.page === input.id ? { ...k, page: null } : k));
        message = 'Resume removed.';
        break;
      case 'line_save':
        lineOf(pageOf(input.id)).find((l) => l.id === input.line)!.text = input.text;
        message = 'Line changed.';
        break;
      case 'line_remove': {
        const p = pageOf(input.id);
        p.sections = p.sections.map((s) => ({
          ...s,
          lines: s.lines.filter((l) => l.id !== input.line),
        }));
        message = 'Line taken out.';
        break;
      }
      case 'line_use': {
        const p = pageOf(input.id);
        const spare = p.spare.find((l) => l.id === input.line)!;
        p.spare = p.spare.filter((l) => l !== spare);
        for (const s of p.sections) {
          const at = s.lines.findIndex((l) => l.id === input.instead);
          if (at >= 0) p.spare.push(...s.lines.splice(at, 1, spare));
          else if (!input.instead && s.lines.some((l) => l.under === spare.under))
            s.lines.push(spare);
        }
        message = 'Line used.';
        break;
      }
      case 'change_say': {
        const p = pageOf(input.id);
        const first = lineOf(p)[0]!;
        p.change = {
          asked: input.text,
          working: false,
          failed: null,
          note: input.text.includes('Kubernetes')
            ? 'Nothing in your work shows Kubernetes. Tell Talaria about it first.'
            : null,
          lines: [{ was: first.text, now: 'Backend engineer for payments and import pipelines' }],
        };
        undoable = false;
        break;
      }
      case 'change_keep': {
        const p = pageOf(input.id);
        lineOf(p)[0]!.text = p.change!.lines[0]!.now;
        p.change = null;
        message = 'Change kept.';
        break;
      }
      case 'change_drop':
        pageOf(input.id).change = null;
        message = 'Change dropped.';
        break;
      case 'gap_dismiss':
        gaps = gaps.filter((g) => g.id !== input.id);
        message = 'Dismissed.';
        break;
    }
    return {
      message,
      token: `resume${++made}`,
      undo: undoable
        ? () => {
            ({ entries, tellings, gaps, kinds, about, skills } = before);
            pages.clear();
            for (const [id, p] of before.pages) pages.set(id, p);
          }
        : null,
    };
  }

  return {
    query,
    act,
    figure: () => ({
      value: String(overview().tailoredThisWeek),
      unit: 'tailored this week',
      detail: null,
      bar: null,
      link: null,
    }),
    /** The AI answers: what was told becomes a highlight. */
    answer() {
      for (const t of tellings.filter((t) => t.state === 'working')) {
        Object.assign(t, {
          state: 'done',
          answer: 'Added 1 highlight to Maplewood.',
          undoable: true,
          entries: ['e1'],
        });
        entries[0]?.highlights.push(
          highlight({ id: `h${++made}`, title: 'Nightly reports', did: t.text, mark: 'new' }),
        );
      }
    },
    /** A page being made is done. */
    finish() {
      for (const p of pages.values())
        if (p.state === 'making')
          Object.assign(p, {
            state: 'ready',
            note: '',
            sections: p.sections.length ? p.sections : sections(),
          });
    },
    /** A page's note moves on. */
    step(note: string) {
      for (const p of pages.values()) if (p.state === 'making') p.note = note;
    },
  };
}

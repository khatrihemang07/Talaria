// The one page Talaria draws. Everything shown comes from data.json, as strings, so nothing
// the user wrote is ever read as markup.

#let d = json("data.json")
#let look = d.look
// Vertical room: 1 is the normal spacing.
#let k = d.spread

#let family = (if look == "sans" { "Lato" } else { "XCharter" }, "Mukta")
#let size = if look == "sans" { 10.3pt } else { 10pt }
#let ink = rgb("#111111")
#let soft = rgb("#3d3d3d")
#let faint = rgb("#9a9a9a")
#let accent = if look == "sans" { rgb("#1f3b5c") } else { ink }

#let indent = 11pt
#let line-gap = 2.5pt * k
#let block-gap = 6.8pt * k
#let section-gap = 10.5pt * k
#let heading-gap = 5.2pt * k

#set document(date: none)
#set page(paper: "a4", margin: 36pt)
#set text(
  font: family,
  size: size,
  fill: ink,
  lang: "en",
  hyphenate: false,
  top-edge: 0.76em,
  bottom-edge: -0.24em,
)
#set par(leading: 0.17em * k, spacing: 0pt, justify: false)
#set block(spacing: 0pt)

#let rich(runs) = runs.map(((bold, t)) => if bold { strong(t) } else { [#t] }).join()

#let linked(url, body) = if url == none { body } else { link(url, body) }

#let side = if look == "refined" { center } else { left }

// A contact is never broken by adding to it, as it is copied from the page. One wider than the
// row stands on its own row, set smaller until it fits, down to `smallest`. One still too wide is
// cut into rows, after a mark of an address where one is near.
#let smallest = 7pt

#let cut(text, most) = {
  let rest = text.clusters()
  let rows = ()
  while rest.len() > most {
    let at = range(most, int(most / 2), step: -1).find(i => rest.at(i - 1) in ("/", "-", ".", "?", "&", "=", "_"))
    if at == none { at = most }
    rows.push(rest.slice(0, at).join())
    rest = rest.slice(at)
  }
  rows.push(rest.join())
  rows
}

#let contacts(list, usual) = context layout(room => {
  let dot = [#h(0.4em)#text(fill: faint)[·]#h(0.15em) ]
  let out = []
  let after-wide = false
  for (i, c) in list.enumerate() {
    let body = rich(c.runs)
    let wide = measure(text(size: usual, body)).width
    let own = wide > room.width
    if i > 0 { out += if own or after-wide { linebreak() } else { dot } }
    after-wide = own
    if not own {
      out += box(linked(c.url, body))
      continue
    }
    // A little under the row's width, as rounding must not wrap it.
    let fitted = usual * (room.width / wide) * 0.99
    if fitted >= smallest {
      out += box(linked(c.url, text(size: fitted, body)))
    } else {
      let all = c.runs.map(((_, t)) => t).join()
      let at-smallest = measure(text(size: smallest, body)).width
      let most = calc.max(1, int(all.clusters().len() * (room.width / at-smallest) * 0.9))
      out += linked(c.url, text(size: smallest, cut(all, most).map(t => box(t)).join(linebreak())))
    }
  }
  out
})

// Name, headline, contacts.
#{
  set align(side)
  block(width: 100%, text(size: if look == "sans" { 23pt } else { 22pt }, weight: "bold", fill: accent, rich(d.name)))
  if d.headline.len() > 0 {
    v(6pt * k)
    [#block(width: 100%, text(size: size + 0.8pt, rich(d.headline)))#label("L0")]
  }
  if d.contacts.len() > 0 {
    v(5pt * k)
    block(width: 100%, text(size: size - 0.5pt, fill: soft, contacts(d.contacts, size - 0.5pt)))
  }
}

#show heading: it => it.body

#let section-title(runs) = {
  let body = rich(runs)
  if look == "refined" {
    let rule = line(length: 100%, stroke: 0.5pt + faint)
    block(width: 100%, breakable: false, grid(
      columns: (1fr, auto, 1fr),
      column-gutter: 9pt,
      align: horizon,
      rule, heading(level: 1, text(size: 11.4pt, weight: "bold", body)), rule,
    ))
  } else if look == "ruled" {
    block(width: 100%, breakable: false, {
      heading(level: 1, text(size: 9.6pt, weight: "bold", tracking: 0.05em, upper(body)))
      v(2.2pt)
      line(length: 100%, stroke: 0.6pt + ink)
    })
  } else {
    block(width: 100%, breakable: false, grid(
      columns: (auto, 1fr),
      column-gutter: 8pt,
      align: horizon,
      heading(level: 1, text(size: 11.6pt, weight: "bold", fill: accent, body)),
      line(length: 100%, stroke: 0.5pt + rgb("#b7c3d3")),
    ))
  }
}

#let entry(h) = {
  let title = {
    text(size: size + 0.5pt, strong(linked(h.url, rich(h.name))))
    if h.about.len() > 0 {
      if look == "refined" [, ] else [ #text(fill: faint)[·] ]
      if look == "sans" { text(fill: soft, rich(h.about)) } else { emph(rich(h.about)) }
    }
  }
  [#block(width: 100%, breakable: false, grid(
    columns: (1fr, auto),
    column-gutter: 12pt,
    align: (left + bottom, right + bottom),
    title,
    text(fill: soft, rich(h.right)),
  ))#label(h.label)]
}

#let item(l) = {
  [#block(width: 100%, breakable: false, inset: (left: if l.bullet { indent } else { 0pt }))[
    #if l.bullet { place(top + left, dx: -indent + 2.2pt)[•] }
    #rich(l.runs)
  ]#label(l.label)]
}

#for section in d.sections {
  v(section-gap)
  section-title(section.title)
  v(heading-gap)
  for (i, b) in section.blocks.enumerate() {
    if i > 0 {
      // Entries stand apart; plain groups of lines do not.
      v(if b.head == none { line-gap } else if section.blocks.at(i - 1).lines.len() == 0 { line-gap + 1.4pt * k } else { block-gap })
    }
    if b.head != none { entry(b.head) }
    for (j, l) in b.lines.enumerate() {
      if j > 0 or b.head != none { v(line-gap) }
      item(l)
    }
  }
}

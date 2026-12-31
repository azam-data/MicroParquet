// The everyday charts of the design gallery: lines, columns, bars, areas, pies and donuts, each drawn with some care. They follow the
// rules, and use the helpers, of `designs.js`, which is read first.
'use strict';

// ---- what they share ----
/** The total of each date, oldest first. */
const dated = (rows, r) => [...by(rows, r.d)].map(([d, z]) => ({ d, v: sum(z, r.v) })).sort((a, b) => (a.d < b.d ? -1 : 1));
/** "Deposits grew 12.3% in a year, to 3,433 Cr". */
const wentTo = (name, a, b, when) => {
  const g = grew(a, b);
  if (g == null) return `${name} went from ${cr(a)} to ${cr(b)} ${when}`;
  return Math.abs(g) < 0.05 ? `${name} did not change ${when}: ${cr(b)}` : `${name} ${g > 0 ? 'grew' : 'fell'} ${Math.abs(g).toFixed(1)}% ${when}, to ${cr(b)}`;
};
const most = (q) => q.reduce((m, x) => (x.v > m.v ? x : m));
/** A number of an axis. */
const ax = (v) => (v ? num(v) : '0');
/** The round values of an axis from `lo` to `hi`. */
const rounds = (lo, hi, n) => {
  const s = nice((hi - lo) / n || 1),
    out = [];
  for (let i = Math.ceil(lo / s - 1e-9); i * s <= hi + s * 1e-9; i++) out.push(i * s);
  return out;
};
/** The left margin that the axis's numbers need. */
const margin = (vs, f) => Math.max(...vs.map((v) => width(f(v), 11))) + 10;
const grid = (vs, Y, l, R, P, f) => vs.map((v) => `<path d="M${f1(l)} ${f1(Y(v))}H${f1(R)}" stroke="${P.grid}"/>` + T(l - 7, Y(v) + 4, f(v), { c: P.mut, a: 'end' })).join('');
/** Words along the foot, as many as fit; the last one always stays. */
const foot = (q, X, l, R, y, P) => {
  let s = '',
    lim = R + 1e3;
  for (let i = q.length - 1; i >= 0; i--) {
    const w = width(q[i], 11),
      x = Math.max(l + w / 2, Math.min(R - w / 2, X(i)));
    if (x + w / 2 > lim) continue;
    s += T(x, y, q[i], { c: P.mut, a: 'middle' });
    lim = x - w / 2 - 14;
  }
  return s;
};
/** Moves labels apart by as little as can be: each is [y, …], the list goes from top to bottom. */
const apart = (lab, gap, top, end) => {
  lab.sort((a, b) => a[0] - b[0]);
  // neighbours that would touch are moved together, around the middle of the places they want
  const runs = [];
  lab.forEach((q, i) => {
    runs.push({ y: q[0] - i * gap, n: 1 });
    while (runs.length > 1 && runs.at(-2).y > runs.at(-1).y) {
      const b = runs.pop(),
        a = runs.pop();
      runs.push({ y: (a.y * a.n + b.y * b.n) / (a.n + b.n), n: a.n + b.n });
    }
  });
  let i = 0;
  runs.forEach((r) => {
    for (let k = 0; k < r.n; k++, i++) lab[i][0] = Math.max(top, Math.min(end - (lab.length - 1) * gap, r.y)) + i * gap;
  });
  return lab;
};
/** Names at the right end of lines or layers: [y, name, value, colour]. */
const ends = (lab, x, room, top, end, P) => {
  const two = (end - top) / lab.length > 30;
  return apart(lab, two ? 29 : 15, top + 6, end - (two ? 13 : 0))
    .map(([y, k, v, c]) =>
      two
        ? `<circle cx="${f1(x + 3)}" cy="${f1(y - 4)}" r="3.5" fill="${c}"/>` + T(x + 12, y, cut(k, room - 12, 12), { c: P.ink, w: 600, s: 12 }) + T(x + 12, y + 13, cut(v, room - 12), { c: P.mut })
        : `<circle cx="${f1(x + 3)}" cy="${f1(y - 4)}" r="3.5" fill="${c}"/>` + T(x + 12, y, cut(k, room - 12), { c: P.ink, w: 600 }),
    )
    .join('');
};
/** A column with a rounded end away from the base line. */
const column = (x, w, y0, y1, r) => {
  const up = y1 <= y0,
    e = Math.min(r, w / 2, Math.abs(y1 - y0)),
    k = up ? 1 : -1;
  return `M${f1(x)} ${f1(y0)}V${f1(y1 + k * e)}Q${f1(x)} ${f1(y1)} ${f1(x + e)} ${f1(y1)}H${f1(x + w - e)}Q${f1(x + w)} ${f1(y1)} ${f1(x + w)} ${f1(y1 + k * e)}V${f1(y0)}Z`;
};
const dot = (x, y, r, c, P) => `<circle cx="${f1(x)}" cy="${f1(y)}" r="${r}" fill="${c}" stroke="${P.bg}" stroke-width="${r > 3 ? 2 : 1}"/>`;
/** What the pointer reads over each date. */
const reads = (n, X, t, B, words) => {
  let s = '';
  for (let i = 0; i < n; i++) {
    const a = i ? (X(i - 1) + X(i)) / 2 : X(0),
      b = i < n - 1 ? (X(i) + X(i + 1)) / 2 : X(i);
    s += `<rect x="${f1(a)}" y="${f1(t)}" width="${f1(Math.max(1, b - a))}" height="${f1(B - t)}" fill="transparent"${tip(words(i))}/>`;
  }
  return s;
};
/** Places along the foot by the date itself, so that a missing month leaves its room. */
const along = (ds, l, R) => {
  const a = +day(ds[0]),
    z = +day(ds.at(-1));
  return (i) => l + ((+day(ds[i]) - a) / (z - a || 1)) * (R - l);
};
/** Groups over dates, largest at the last date first; the small ones together as "Other". */
const layers = (rows, r, top) => {
  const ds = [...new Set(rows.map((x) => x[r.d]))].sort();
  twoDates(ds);
  const G = [...by(fold(rows, r.g, r.v, top), r.g)].map(([k, z]) => {
    const at = by(z, r.d);
    return { k, p: ds.map((d) => (at.has(d) ? sum(at.get(d), r.v) : null)) };
  });
  G.sort((a, b) => (a.k === 'Other') - (b.k === 'Other') || (b.p.at(-1) ?? 0) - (a.p.at(-1) ?? 0));
  return { ds, G, all: ds.map((_, i) => G.reduce((s, g) => s + (g.p[i] ?? 0), 0)) };
};
/** The parts of a whole, largest first. */
const parts = (rows, r, top) => {
  const q = [...by(fold(rows, r.g, r.v, top), r.g)].map(([k, z]) => ({ k, v: sum(z, r.v) }));
  q.sort((a, b) => (a.k === 'Other') - (b.k === 'Other') || b.v - a.v);
  const all = q.reduce((s, x) => s + x.v, 0),
    big = most(q.some((x) => x.k !== 'Other') ? q.filter((x) => x.k !== 'Other') : q);
  q.forEach((x) => (x.sh = (x.v / all) * 100));
  return { q, all, big };
};
const share = (v) => (v > 0 && v < 1 ? '<1%' : v.toFixed(0) + '%');
const inkOf = (k, i, P) => (k === 'Other' ? P.mut : P.s[i % P.s.length]);
/** A line of dates: its room, its scale and its last value on the right. */
const lineRoom = (q, W, H, P, m, zero, top) => {
  const hi0 = Math.max(...q.map((x) => x.v)),
    lo0 = Math.min(...q.map((x) => x.v)),
    pad = (hi0 - lo0 || Math.abs(hi0) || 1) * 0.12,
    lo = zero ? Math.min(0, lo0) : lo0 - pad,
    hi = hi0 + (zero ? 0 : pad),
    vs = rounds(lo, hi, 4),
    l = m ? 4 : margin(vs, ax),
    R = W - (m ? 5 : tw(cr(q.at(-1).v), 13) + 14),
    t = m ? 6 : top,
    B = H - (m ? 4 : 26);
  return { vs, l, R, t, B, X: along(q.map((x) => x.d), l + 4, R), Y: (v) => t + ((hi - v) / (hi - lo || 1)) * (B - t) };
};
const peakAndLast = (q, o, P, m, c) => {
  const top = most(q),
    i = q.indexOf(top),
    n = q.length - 1;
  let s = dot(o.X(n), o.Y(q[n].v), m ? 2.6 : 5, c, P);
  if (m) return s;
  s += T(o.X(n) + 10, o.Y(q[n].v) + 4.5, cr(q[n].v), { c: P.ink, w: 700, s: 13 });
  if (i !== n) {
    const w = tw(cr(top.v)) / 2;
    s += dot(o.X(i), o.Y(top.v), 4, c, P) + T(Math.max(o.l + w, Math.min(o.R - w, o.X(i))), o.Y(top.v) - 10, cr(top.v), { c: P.ink2, w: 600, a: 'middle', halo: P.bg });
  }
  return s;
};
const trend = (rows, r) => {
  const q = dated(rows, r),
    ds = q.map((x) => x.d);
  twoDates(ds);
  const top = most(q),
    p = pace(ds);
  return { q, p, top, say: wentTo(N[r.v], q[0].v, q.at(-1).v, span(ds[0], ds.at(-1))), sub: `The highest was ${cr(top.v)} (${dateText(top.d, p)}). ${dateText(ds[0], p)} to ${dateText(ds.at(-1), p)}.` };
};

// ---- lines and areas ----
/* A smoothed line */
D['e-smooth'] = {
  calc: trend,
  draw(d, W, H, P, m) {
    const o = lineRoom(d.q, W, H, P, m, false, 24),
      c = P.s[0];
    return (
      (m ? '' : grid(o.vs, o.Y, o.l, o.R, P, ax) + foot(d.q.map((x) => dateText(x.d, d.p)), o.X, o.l, o.R, H - 7, P)) +
      `<path d="${mono(d.q.map((x, i) => [o.X(i), o.Y(x.v)]))}" fill="none" stroke="${c}" stroke-width="${m ? 2 : 3}" stroke-linecap="round" stroke-linejoin="round"/>` +
      peakAndLast(d.q, o, P, m, c) +
      (m ? '' : reads(d.q.length, o.X, o.t, o.B, (i) => `${dateText(d.q[i].d, d.p)} · ${cr(d.q[i].v)}`))
    );
  },
};

/* A soft area under a smoothed line */
D['e-area'] = {
  calc: trend,
  draw(d, W, H, P, m) {
    const o = lineRoom(d.q, W, H, P, m, true, 24),
      c = P.s[0],
      n = d.q.length - 1,
      g = gid(),
      top = mono(d.q.map((x, i) => [o.X(i), o.Y(x.v)]));
    return (
      (m ? '' : grid(o.vs, o.Y, o.l, o.R, P, ax) + foot(d.q.map((x) => dateText(x.d, d.p)), o.X, o.l, o.R, H - 7, P)) +
      `<defs><linearGradient id="${g}" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="${c}" stop-opacity=".5"/><stop offset="1" stop-color="${c}" stop-opacity=".06"/></linearGradient></defs>` +
      `<path d="${top}L${f1(o.X(n))} ${f1(o.Y(0))}L${f1(o.X(0))} ${f1(o.Y(0))}Z" fill="url(#${g})"/><path d="${top}" fill="none" stroke="${c}" stroke-width="${m ? 1.6 : 2.4}" stroke-linejoin="round"/>` +
      peakAndLast(d.q, o, P, m, c) +
      (m ? '' : reads(n + 1, o.X, o.t, o.B, (i) => `${dateText(d.q[i].d, d.p)} · ${cr(d.q[i].v)}`))
    );
  },
};

/* Several smoothed lines, each named at its end */
D['e-lines'] = {
  calc(rows, r) {
    const d = layers(rows, r, 7),
      q = d.G.map((g) => ({ g, a: g.p[0], z: g.p.at(-1) })).filter((x) => x.g.k !== 'Other' && x.a > 0 && x.z != null),
      w = q.reduce((m, x) => (!m || grew(x.a, x.z) > grew(m.a, m.z) ? x : m), null),
      when = span(d.ds[0], d.ds.at(-1));
    return {
      ...d,
      w: w && w.g,
      say: !w ? `${d.G[0].k} is the highest, at ${cr(d.G[0].p.at(-1) ?? 0)}` : grew(w.a, w.z) > 0 ? `${w.g.k} grew the most: ${grown(grew(w.a, w.z))} ${when}` : `Nothing grew ${when}; ${w.g.k} fell the least`,
      sub: `${N[r.v]} of each ${low(N[r.g])}, ${my(d.ds[0])} to ${my(d.ds.at(-1))}.`,
    };
  },
  draw(d, W, H, P, m) {
    const vs0 = d.G.flatMap((g) => g.p.filter((v) => v != null)),
      hi = Math.max(0, ...vs0),
      lo = Math.min(0, ...vs0),
      vs = rounds(lo, hi, 4),
      rr = m ? 5 : Math.min(150, W * 0.3),
      l = m ? 4 : margin(vs, ax),
      R = W - rr,
      t = m ? 6 : 10,
      B = H - (m ? 4 : 26),
      X = along(d.ds, l + 4, R),
      Y = (v) => t + ((hi - v) / (hi - lo || 1)) * (B - t),
      lab = [];
    let s = m ? '' : grid(vs, Y, l, R, P, ax) + foot(d.ds.map(my), X, l, R, H - 7, P);
    [...d.G].reverse().forEach((g) => {
      const c = inkOf(g.k, d.G.indexOf(g), P);
      // a date without a row is a gap in the line, not a zero
      let run = [],
        last = null;
      const put = () => {
        if (run.length > 1) s += `<path d="${mono(run)}" fill="none" stroke="${c}" stroke-width="${m ? 1.6 : g === d.w ? 3.4 : 2.2}" stroke-linecap="round" stroke-linejoin="round"/>`;
        else if (run.length) s += dot(run[0][0], run[0][1], m ? 2 : 3.4, c, P);
        run = [];
      };
      g.p.forEach((v, i) => {
        if (v == null) return put();
        run.push([X(i), Y(v)]);
        last = [X(i), Y(v), v];
      });
      put();
      if (last && !m) {
        s += dot(last[0], last[1], 4, c, P);
        lab.push([last[1] + 4, g.k, cr(last[2]), c]);
      }
    });
    return m ? s : s + ends(lab, R + 12, rr - 14, t, B, P) + reads(d.ds.length, X, t, B, (i) => [my(d.ds[i]), ...d.G.filter((g) => g.p[i] != null).map((g) => `${g.k} ${cr(g.p[i])}`)].join(' · '));
  },
};

/* The last twelve months against the twelve before */
D['e-years'] = {
  calc(rows, r) {
    const q = dated(rows, r),
      at = new Map(q.map((x) => [x.d.slice(0, 7), x])),
      z = q.at(-1),
      [y, mo] = z.d.split('-').map(Number),
      key = (back) => {
        const k = y * 12 + mo - 1 - back;
        return `${Math.floor(k / 12)}-${String((k % 12) + 1).padStart(2, '0')}`;
      },
      now = [...Array(12)].map((_, i) => at.get(key(11 - i)) ?? null),
      was = [...Array(12)].map((_, i) => at.get(key(23 - i)) ?? null);
    if (was.filter(Boolean).length < 2) fail(`"${N[r.d]}" does not go back far enough. This design compares two years, so it needs at least 14 months.`);
    if (!was[11]) fail(`There is no row for ${MON[mo - 1]} ${y - 1}, so ${my(z.d)} has nothing to be compared with.`);
    const g = grew(was[11].v, z.v);
    return {
      now,
      was,
      m0: mo % 12,
      say: g == null ? `${N[r.v]} went from ${cr(was[11].v)} to ${cr(z.v)} in a year` : `${my(z.d)} is ${Math.abs(g).toFixed(1)}% ${g < 0 ? 'below' : 'above'} ${my(was[11].d)}`,
      sub: `${N[r.v]} was ${cr(was[11].v)} then and is ${cr(z.v)} now. Each month is compared with the same month a year before.`,
    };
  },
  draw(d, W, H, P, m) {
    const v0 = [...d.now, ...d.was].filter(Boolean).map((x) => x.v),
      pad = (Math.max(...v0) - Math.min(...v0) || Math.abs(v0[0]) || 1) * 0.12,
      hi = Math.max(...v0) + pad,
      lo = Math.min(...v0) - pad,
      vs = rounds(lo, hi, 4),
      rr = m ? 5 : Math.min(130, W * 0.28),
      l = m ? 4 : margin(vs, ax),
      R = W - rr,
      t = m ? 6 : 10,
      B = H - (m ? 4 : 26),
      X = (i) => l + 4 + (i / 11) * (R - l - 4),
      Y = (v) => t + ((hi - v) / (hi - lo)) * (B - t),
      pts = (q) => q.map((x, i) => x && [X(i), Y(x.v)]).filter(Boolean),
      a = pts(d.was),
      b = pts(d.now);
    let s = m ? '' : grid(vs, Y, l, R, P, ax) + foot([...Array(12)].map((_, i) => MON[(d.m0 + i) % 12]), X, l, R, H - 7, P);
    if (a.length === 12 && b.length === 12) s += `<path d="${mono(b)}L${[...a].reverse().map((p) => f1(p[0]) + ' ' + f1(p[1])).join('L')}Z" fill="${P.s[0]}" opacity=".1"/>`;
    s += `<path d="${mono(a)}" fill="none" stroke="${P.mut}" stroke-width="${m ? 1.4 : 2}" stroke-linecap="round"/><path d="${mono(b)}" fill="none" stroke="${P.s[0]}" stroke-width="${m ? 2 : 3.2}" stroke-linecap="round"/>`;
    if (m) return s;
    s += dot(X(11), a.at(-1)[1], 4, P.mut, P) + dot(X(11), b.at(-1)[1], 5, P.s[0], P);
    s += ends(
      [
        [b.at(-1)[1] + 4, 'Last 12 months', cr(d.now[11].v), P.s[0]],
        [a.at(-1)[1] + 4, 'The 12 before', cr(d.was[11].v), P.mut],
      ],
      R + 12,
      rr - 14,
      t,
      B,
      P,
    );
    return s + reads(12, X, t, B, (i) => [d.now[i], d.was[i]].filter(Boolean).map((x) => `${my(x.d)} ${cr(x.v)}`).join(' · ') || 'No rows');
  },
};

/* A rate that stays until it is changed */
D['e-steps'] = {
  calc(rows, r) {
    const q = rows.map((x) => ({ d: x[r.d], v: x[r.v] })).sort((a, b) => (a.d < b.d ? -1 : 1));
    twoDates(q.map((x) => x.d));
    const c = q.map((x, i) => (i && Math.abs(x.v - q[i - 1].v) > 1e-9 ? i : 0)).filter(Boolean),
      z = c.at(-1),
      a = q[0],
      e = q.at(-1);
    return {
      q,
      c,
      p: pace(q.map((x) => x.d)),
      say: z ? `${N[r.v]} changed ${c.length === 1 ? 'once' : c.length + ' times'}, last to ${pc(q[z].v)} in ${my(q[z].d)}` : `${N[r.v]} stayed at ${pc(e.v)} all the time`,
      sub: `It went from ${pc(a.v)} (${dm(a.d)} ${a.d.slice(0, 4)}) to ${pc(e.v)} (${dm(e.d)} ${e.d.slice(0, 4)}).`,
    };
  },
  draw(d, W, H, P, m) {
    const v0 = d.q.map((x) => x.v),
      pad = (Math.max(...v0) - Math.min(...v0) || 1) * 0.15,
      hi = Math.max(...v0) + pad,
      lo = Math.min(...v0) - pad,
      pct = (v) => +v.toFixed(2) + '%',
      vs = rounds(lo, hi, 4),
      l = m ? 4 : margin(vs, pct),
      n = d.q.length - 1,
      R = W - (m ? 4 : tw(pc(d.q[n].v), 13) + 14),
      t = m ? 6 : 20,
      B = H - (m ? 4 : 26),
      X = along(d.q.map((x) => x.d), l + 4, R),
      Y = (v) => t + ((hi - v) / (hi - lo)) * (B - t),
      c = P.s[0],
      path = d.q.map((x, i) => (i ? `H${f1(X(i))}V${f1(Y(x.v))}` : `M${f1(X(0))} ${f1(Y(x.v))}`)).join('');
    let s = m ? '' : grid(vs, Y, l, R, P, pct) + foot(d.q.map((x) => my(x.d)), X, l, R, H - 7, P);
    s += `<path d="${path}V${f1(B)}H${f1(X(0))}Z" fill="${c}" opacity=".12"/><path d="${path}" fill="none" stroke="${c}" stroke-width="${m ? 2 : 3}" stroke-linejoin="round"/>`;
    if (m) return s;
    // each level has its value over it, where there is room before the next one
    let lim = R + 4;
    [0, ...d.c].reverse().forEach((i) => {
      const w = tw(pc(d.q[i].v)),
        x = X(i) + 2;
      if (i === (d.c.at(-1) ?? 0) || x + w > lim) return;
      s += T(x, Y(d.q[i].v) - 7, pc(d.q[i].v), { c: P.ink2, w: 600, halo: P.bg });
      lim = x - 8;
    });
    return s + dot(X(n), Y(d.q[n].v), 5, c, P) + T(R + 10, Y(d.q[n].v) + 4.5, pc(d.q[n].v), { c: P.ink, w: 700, s: 13 }) + reads(n + 1, X, t, B, (i) => `${dateText(d.q[i].d, d.p)} · ${pc(d.q[i].v)}`);
  },
};

/* Layers of a total over time */
D['e-mix'] = {
  calc(rows, r) {
    const d = layers(rows, r, 7),
      z = d.all.at(-1);
    if (!(z > 0)) fail(`"${N[r.v]}" adds up to nothing on the last date, so there are no shares to show.`);
    const g = d.G[0];
    return { ...d, say: `${g.k} is the largest part: ${share(((g.p.at(-1) ?? 0) / z) * 100)} of ${cr(z)}`, sub: `${wentTo('The total', d.all[0], z, span(d.ds[0], d.ds.at(-1)))}.` };
  },
  draw(d, W, H, P, m) {
    const hi = Math.max(...d.all),
      vs = rounds(0, hi, 4),
      rr = m ? 4 : Math.min(150, W * 0.3),
      l = m ? 4 : margin(vs, ax),
      R = W - rr,
      t = m ? 5 : 10,
      B = H - (m ? 4 : 26),
      n = d.ds.length - 1,
      X = along(d.ds, l + 2, R),
      Y = (v) => t + ((hi - v) / hi) * (B - t),
      base = d.ds.map(() => 0),
      lab = [],
      out = [];
    d.G.forEach((g, i) => {
      const from = base[n];
      g.p.forEach((v, j) => (base[j] += v ?? 0));
      // each layer goes down to the foot and the one under it covers it, so no gap ever shows between two curves
      out.unshift(
        `<path d="${mono(base.map((v, j) => [X(j), Y(v)]))}L${f1(X(n))} ${f1(B)}L${f1(X(0))} ${f1(B)}Z" fill="${mix(inkOf(g.k, i, P), P.bg, 0.12)}" stroke="${P.bg}" stroke-width="${m ? 0.8 : 1.6}"/>`,
      );
      lab.push([(Y(from) + Y(base[n])) / 2 + 4, g.k, `${cr(g.p[n] ?? 0)}, ${share(((g.p[n] ?? 0) / d.all[n]) * 100)}`, inkOf(g.k, i, P)]);
    });
    return (
      (m ? '' : grid(vs, Y, l, R, P, ax) + foot(d.ds.map(my), X, l, R, H - 7, P)) +
      out.join('') +
      (m ? '' : ends(lab, R + 10, rr - 12, t, B, P) + reads(n + 1, X, t, B, (i) => [my(d.ds[i]), `${cr(d.all[i])} in all`, ...d.G.map((g) => `${g.k} ${cr(g.p[i] ?? 0)}`)].join(' · ')))
    );
  },
};

// ---- columns and bars ----
/* A column for each month, the best one in colour, and the average */
D['e-months'] = {
  calc(rows, r) {
    const q = dated(rows, r);
    twoDates(q.map((x) => x.d));
    const av = q.reduce((s, x) => s + x.v, 0) / q.length,
      top = most(q),
      over = av > 0 ? (top.v / av - 1) * 100 : null;
    return {
      q,
      av,
      top,
      say: `${my(top.d)} is the highest, at ${cr(top.v)}${over == null ? '' : `, ${over.toFixed(over < 10 ? 1 : 0)}% above the average`}`,
      sub: `The average of the ${q.length} months is ${cr(av)}; ${q.filter((x) => x.v > av).length} of them are above it.`,
    };
  },
  draw(d, W, H, P, m) {
    const hi = Math.max(0, ...d.q.map((x) => x.v)),
      lo = Math.min(0, ...d.q.map((x) => x.v)),
      vs = rounds(lo, hi, 4),
      n = d.q.length,
      rr = m ? 3 : Math.max(tw(cr(d.av), 12), tw('Average', 11)) + 12,
      l = m ? 3 : margin(vs, ax),
      R = W - rr,
      t = m ? 5 : 22,
      B = H - (m ? 3 : lo < 0 ? 40 : 26),
      st = (R - l) / n,
      bw = Math.max(1, Math.min(46, st * 0.68)),
      X = (i) => l + (i + 0.5) * st,
      Y = (v) => t + ((hi - v) / (hi - lo || 1)) * (B - t),
      c = P.s[0],
      all = !m && Math.max(...d.q.map((x) => tw(num(x.v)))) + 5 < st;
    let s = m ? '' : grid(vs, Y, l, R, P, ax) + foot(d.q.map((x) => my(x.d)), X, l, R, H - 7, P);
    d.q.forEach((x, i) => {
      const on = x === d.top;
      s += `<path d="${column(X(i) - bw / 2, bw, Y(0), Y(x.v), m ? 1.5 : 4)}" fill="${on ? c : mix(c, P.bg, 0.55)}"${tip(`${my(x.d)} · ${cr(x.v)}`)}/>`;
    });
    if (m) return s + `<path d="M${l} ${f1(Y(d.av))}H${R}" stroke="${P.ink}" stroke-width="1"/>`;
    s += `<path d="M${f1(l)} ${f1(Y(d.av))}H${f1(R)}" stroke="${P.ink}" stroke-width="1.4" stroke-dasharray="5 4"/>` + T(R + 7, Y(d.av) - 1, 'Average', { c: P.mut }) + T(R + 7, Y(d.av) + 13, cr(d.av), { c: P.ink, w: 700, s: 12 });
    d.q.forEach((x, i) => {
      if (!all && x !== d.top) return;
      const w = tw(num(x.v), 11.5) / 2;
      s += T(Math.max(l + w, Math.min(R - w, X(i))), x.v < 0 ? Y(x.v) + 14 : Y(x.v) - 6, num(x.v), { c: x === d.top ? P.ink : P.ink2, w: x === d.top ? 700 : 600, s: 11.5, a: 'middle', halo: P.bg });
    });
    return s;
  },
};

/* A ranking with round ends */
D['e-ranked'] = {
  calc(rows, r) {
    const d = parts(rows, r, 10),
      two = d.q.filter((x) => x.k !== 'Other').slice(0, 3);
    return { ...d, say: `${d.big.k} is first, with ${share(d.big.sh)} of the total`, sub: `The first ${two.length === 1 ? 'one holds' : `${two.length} hold`} ${share(two.reduce((s, x) => s + x.sh, 0))} of ${cr(d.all)}. ${N[r.v]} by ${low(N[r.g])}.` };
  },
  draw(d, W, H, P, m) {
    const n = d.q.length,
      h = H / n,
      bh = Math.min(m ? 9 : 22, h * 0.62),
      l = m ? 3 : Math.min(W * 0.32, Math.max(...d.q.map((x) => tw(x.k, 12))) + 14),
      wv = m ? 0 : Math.max(...d.q.map((x) => tw(cr(x.v), 12))),
      rr = m ? 3 : wv + 52,
      mx = Math.max(...d.q.map((x) => x.v));
    return d.q
      .map((x, i) => {
        const y = (i + 0.5) * h,
          w = Math.max(bh, (x.v / mx) * (W - l - rr)),
          c = x.k === 'Other' ? P.mut : x === d.big ? P.s[0] : mix(P.s[0], P.bg, 0.35);
        return (
          `<rect x="${f1(l)}" y="${f1(y - bh / 2)}" width="${f1(W - l - rr)}" height="${f1(bh)}" rx="${f1(bh / 2)}" fill="${P.soft}" opacity=".35"/><rect x="${f1(l)}" y="${f1(y - bh / 2)}" width="${f1(w)}" height="${f1(bh)}" rx="${f1(bh / 2)}" fill="${c}"${tip(`${x.k} · ${cr(x.v)} · ${x.sh.toFixed(1)}%`)}/>` +
          (m ? '' : T(0, y + 4, cut(x.k, l - 10, 12), { c: P.ink, w: 600, s: 12 }) + T(W - 42, y + 4, cr(x.v), { c: P.ink, w: 700, s: 12, a: 'end' }) + T(W, y + 4, share(x.sh), { c: P.mut, a: 'end' }))
        );
      })
      .join('');
  },
};

/* Stacked columns with their totals */
D['e-stack'] = {
  calc(rows, r) {
    const d = layers(rows, r, 6),
      a = d.all[0],
      z = d.all.at(-1),
      up = d.G.map((g) => [g.k, (g.p.at(-1) ?? 0) - (g.p[0] ?? 0)]).reduce((m, x) => ((z >= a ? x[1] > m[1] : x[1] < m[1]) ? x : m));
    return { ...d, say: wentTo('The total', a, z, span(d.ds[0], d.ds.at(-1))), sub: `${up[0]} moved it the most: ${sg(up[1])}${unit()}. ${N[r.v]} by ${low(N[r.g])}.` };
  },
  draw(d, W, H, P, m) {
    const hi = Math.max(...d.all),
      vs = rounds(0, hi, 4),
      n = d.ds.length,
      rr = m ? 3 : Math.min(150, W * 0.3),
      l = m ? 3 : margin(vs, ax),
      R = W - rr,
      t = m ? 4 : 22,
      B = H - (m ? 3 : 26),
      st = (R - l) / n,
      bw = Math.max(1, Math.min(54, st * 0.72)),
      X = (i) => l + (i + 0.5) * st,
      Y = (v) => t + ((hi - v) / hi) * (B - t),
      lab = [];
    let s = m ? '' : grid(vs, Y, l, R, P, ax) + foot(d.ds.map(my), X, l, R, H - 7, P),
      lim = W;
    for (let i = n - 1; i >= 0; i--) {
      let at = 0;
      d.G.forEach((g, k) => {
        const v = g.p[i] ?? 0;
        if (v > 0) {
          const y1 = Y(at + v),
            y0 = Y(at);
          s += `<rect x="${f1(X(i) - bw / 2)}" y="${f1(y1)}" width="${f1(bw)}" height="${f1(Math.max(0.4, y0 - y1 - (y0 - y1 > 3 ? (m ? 0.7 : 1.5) : 0)))}" fill="${inkOf(g.k, k, P)}"${tip(`${my(d.ds[i])} · ${g.k} · ${cr(v)}`)}/>`;
        }
        if (i === n - 1) lab.push([(Y(at) + Y(at + v)) / 2 + 4, g.k, cr(v), inkOf(g.k, k, P)]);
        at += v;
      });
      const w = tw(num(d.all[i]), 11.5) / 2,
        x = Math.max(l + w, Math.min(R + 8 - w, X(i)));
      if (!m && x + w < lim) {
        s += T(x, Y(d.all[i]) - 6, num(d.all[i]), { c: P.ink, w: 700, s: 11.5, a: 'middle', halo: P.bg });
        lim = x - w - 6;
      }
    }
    return m ? s : s + ends(lab, R + 10, rr - 12, t, B, P);
  },
};

/* Columns with a rate over them: two scales, so two bands and never two axes on one */
D['e-combo'] = {
  calc(rows, r) {
    const q = [...by(rows, r.d)].map(([d, z]) => ({ d, v: sum(z, r.v), r: wavg(z, r.r, r.v) })).sort((a, b) => (a.d < b.d ? -1 : 1));
    twoDates(q.map((x) => x.d));
    const a = q[0],
      z = q.at(-1),
      gap = z.r - a.r,
      g = grew(a.v, z.v),
      when = span(a.d, z.d);
    return {
      q,
      v: N[r.v],
      r: N[r.r],
      say: `${N[r.v]} ${g == null ? `went to ${cr(z.v)}` : `${g < 0 ? 'fell' : 'grew'} ${Math.abs(g).toFixed(1)}%`} while ${low(N[r.r])} ${Math.abs(gap) < 0.005 ? 'did not change' : `${gap < 0 ? 'fell' : 'rose'} ${Math.abs(gap).toFixed(2)} points`}`,
      sub: `${cap(when)}: ${cr(a.v)} to ${cr(z.v)}, and ${pc(a.r)} to ${pc(z.r)}. The rate is weighted by ${low(N[r.v])}.`,
    };
  },
  draw(d, W, H, P, m) {
    const n = d.q.length,
      hi = Math.max(...d.q.map((x) => x.v)),
      vs = rounds(0, hi, 3),
      l = m ? 3 : margin(vs, ax),
      R = W - (m ? 3 : tw(pc(d.q[n - 1].r), 12.5) + 12),
      t = m ? 5 : 22,
      split = H * 0.36,
      top = split + (m ? 4 : 26),
      B = H - (m ? 3 : 26),
      st = (R - l) / n,
      bw = Math.max(1, Math.min(46, st * 0.68)),
      X = (i) => l + (i + 0.5) * st,
      Y = (v) => top + ((hi - v) / hi) * (B - top),
      rh = Math.max(...d.q.map((x) => x.r)),
      rl = Math.min(...d.q.map((x) => x.r)),
      Z = (v) => (rh === rl ? (t + split) / 2 : t + ((rh - v) / (rh - rl)) * (split - t - (m ? 2 : 14))),
      c = P.s[2];
    let s = m ? '' : grid(vs, Y, l, R, P, ax) + foot(d.q.map((x) => my(x.d)), X, l, R, H - 7, P);
    d.q.forEach((x, i) => {
      s += `<path d="${column(X(i) - bw / 2, bw, Y(0), Y(x.v), m ? 1.5 : 4)}" fill="${P.s[0]}"${tip(`${my(x.d)} · ${cr(x.v)} · ${pc(x.r)}`)}/>`;
    });
    s += `<path d="${mono(d.q.map((x, i) => [X(i), Z(x.r)]))}" fill="none" stroke="${c}" stroke-width="${m ? 1.8 : 3}" stroke-linecap="round" stroke-linejoin="round"/>` + dot(X(n - 1), Z(d.q[n - 1].r), m ? 2.4 : 5, c, P);
    if (m) return s;
    const first = tw(pc(d.q[0].r));
    return (
      s +
      T(X(n - 1) + 10, Z(d.q[n - 1].r) + 4.5, pc(d.q[n - 1].r), { c: P.ink, w: 700, s: 12.5 }) +
      T(Math.max(l, X(0) - first / 2), Z(d.q[0].r) - 9, pc(d.q[0].r), { c: P.ink2, w: 600, halo: P.bg }) +
      T(0, 9, cut(d.r, W), { c: P.ink2, w: 600 }) +
      T(0, split + 12, cut(d.v, W), { c: P.ink2, w: 600 })
    );
  },
};

// ---- parts of a whole ----
/** The slices, clockwise from the top. */
const slices = (d, x, y, r0, r1, P, m) => {
  let a = -Math.PI / 2;
  return d.q
    .map((q, i) => {
      const b = a + Math.min((q.v / d.all) * Math.PI * 2, Math.PI * 2 - 0.0005),
        s = q.v > 0 ? `<path d="${wedge(x, y, r0, r1, a, b)}" fill="${inkOf(q.k, i, P)}" stroke="${P.bg}" stroke-width="${m ? 1 : 2.4}"${tip(`${q.k} · ${cr(q.v)} · ${q.sh.toFixed(1)}%`)}/>` : '';
      q.mid = (a + b) / 2;
      a = b;
      return s;
    })
    .join('');
};
const partsSay = (rows, r) => {
  const d = parts(rows, r, 7);
  return { ...d, say: d.q.length === 1 ? `${d.big.k} is all of it: ${cr(d.all)}` : `${d.big.k} is the largest part: ${share(d.big.sh)}`, sub: `${N[r.v]} by ${low(N[r.g])}, ${cr(d.all)} in all.` };
};

/* A donut with its parts written beside it */
D['e-donut'] = {
  calc: partsSay,
  draw(d, W, H, P, m) {
    const R = Math.min(H, m ? W : W * 0.46) / 2 - (m ? 3 : 4),
      x = m ? W / 2 : R + 4,
      y = H / 2,
      r0 = R * 0.62;
    let s = slices(d, x, y, r0, R, P, m);
    if (m) return s;
    let z = 24;
    while (z > 10 && tw(cr(d.all), z) > r0 * 1.7) z--;
    s += T(x, y - z * 0.45, 'Total', { c: P.mut, a: 'middle' }) + T(x, y + z * 0.6, cr(d.all), { c: P.ink, w: 700, s: z, a: 'middle' });
    const n = d.q.length,
      h = Math.min(38, H / n),
      l = x + R + 22,
      y0 = y - (n * h) / 2;
    d.q.forEach((q, i) => {
      const at = y0 + (i + 0.5) * h,
        two = h >= 32,
        pw = tw('100%', 13) + 8;
      s += `<rect x="${f1(l)}" y="${f1(at - 6)}" width="11" height="11" rx="3" fill="${inkOf(q.k, i, P)}"/>`;
      if (two) s += T(l + 18, at - 1, cut(q.k, W - l - 18 - pw, 12), { c: P.ink, w: 600, s: 12 }) + T(l + 18, at + 13, cut(cr(q.v), W - l - 18 - pw), { c: P.mut });
      else s += T(l + 18, at + 4, cut(q.k, W - l - 18 - pw), { c: P.ink, w: 600 });
      s += T(W, at + 4, share(q.sh), { c: P.ink, w: 700, s: 13, a: 'end' });
    });
    return s;
  },
};

/* A pie with each name beside its slice */
D['e-pie'] = {
  calc: partsSay,
  draw(d, W, H, P, m) {
    const side = m ? 0 : Math.min(150, W * 0.27),
      R = Math.min(H / 2 - (m ? 3 : 8), W / 2 - (m ? 3 : side + 22)),
      x = W / 2,
      y = H / 2;
    let s = slices(d, x, y, 0, R, P, m);
    if (m) return s;
    const lab = [[], []];
    d.q.forEach((q, i) => {
      if (!(q.v > 0)) return;
      const right = Math.cos(q.mid) >= 0;
      if (q.sh >= 9) s += T(x + R * 0.64 * Math.cos(q.mid), y + R * 0.64 * Math.sin(q.mid) + 5, share(q.sh), { c: P.on, w: 700, s: 13, a: 'middle' });
      lab[+right].push([y + (R + 10) * Math.sin(q.mid) + 2, q, inkOf(q.k, i, P)]);
    });
    lab.forEach((q, right) =>
      apart(q, Math.min(30, (H - 24) / Math.max(1, q.length)), 12, H - 16).forEach(([ly, p, c]) => {
        const edge = right ? x + R + 16 : x - R - 16,
          at = right ? edge + 5 : edge - 5,
          o = { a: right ? 'start' : 'end' },
          room = right ? W - at : at;
        s +=
          `<path d="M${f1(x + (R + 2) * Math.cos(p.mid))} ${f1(y + (R + 2) * Math.sin(p.mid))}L${f1(edge)} ${f1(ly - 3)}" fill="none" stroke="${c}" stroke-width="1.3"/>` +
          T(at, ly, cut(p.k, room, 12), { ...o, c: P.ink, w: 600, s: 12 }) +
          (H - 24 >= 30 * q.length ? T(at, ly + 13, cut(p.sh >= 9 ? cr(p.v) : `${cr(p.v)}, ${share(p.sh)}`, room), { ...o, c: P.mut }) : '');
      }),
    );
    return s;
  },
};

// the ones that draw an amount as a size, and those that also draw below zero (see `checked`)
Object.assign(SIZES, { 'e-area': 'v', 'e-stack': 'v', 'e-mix': 'v', 'e-ranked': 'v', 'e-donut': 'v', 'e-pie': 'v', 'e-combo': 'v' });
Object.assign(MOVES, { 'e-smooth': 'v', 'e-lines': 'v', 'e-years': 'v', 'e-months': 'v' });

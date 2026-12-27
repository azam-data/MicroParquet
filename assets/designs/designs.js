// The ready-made designs of the design gallery: what each one says about its numbers (`calc`) and how it is drawn at any size (`draw`).
//
// The app does the reading and adding up (`src/designs/data.rs`): `rows` holds one row for each group, with amounts in the unit `U`,
// each rate already weighted by its balance, and each balance read on its last date. A design only works with those rows. The words
// name the user's own columns (`N`), so that they stay true for any table. A table that can't be drawn is refused with `fail`.
'use strict';
const D = {};
let U = '', // the unit of the amounts: 'Cr', 'M' or nothing
  N = {}, // the name of the column picked for each part of the design
  PCT = {}; // the parts whose column holds percentages

const fail = (why) => {
  throw { why };
};
const esc = (s) => String(s).replace(/[&<>"']/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' })[c]);
const f1 = (n) => Math.round(n * 10) / 10;
const commas = (s) => s.replace(/\B(?=(\d{3})+(?!\d))/g, ',');
const num = (v) => {
  const a = Math.abs(v);
  return (v < 0 && +a.toFixed(2) ? '−' : '') + (a >= 100 ? commas(String(Math.round(a))) : a && a < 0.1 ? a.toFixed(2) : !U && Number.isInteger(a) ? String(a) : a.toFixed(1));
};
const unit = () => (U.length > 1 ? ' ' + U : U);
const cr = (v) => num(v) + unit();
const sg = (v) => (v > 0 ? '+' : '') + num(v);
const pc = (v) => v.toFixed(2) + '%';
/** A figure that is not an amount: with a percent sign when its column holds percentages. */
const fig = (v, k) => (v < 0 ? '−' : '') + commas(String(+Math.abs(v).toFixed(2))) + (PCT[k] ? '%' : '');
const width = (s, z, bold) => (__textWidth(String(s), !!bold) * z) / 100;
const T = (x, y, s, o = {}) =>
  `<text x="${f1(x)}" y="${f1(y)}" font-size="${o.s || 11}" fill="${o.c}"${o.w ? ` font-weight="${o.w}"` : ''}${o.a ? ` text-anchor="${o.a}"` : ''}${o.halo ? ` data-halo="${o.halo}"` : ''}>${esc(s)}</text>`;
const tw = (s, z = 11) => width(s, z, true);
/** The text cut to the room there is. */
const cut = (s, w, z = 11) => {
  s = String(s);
  if (tw(s, z) <= w) return s;
  let n = s.length;
  while (n > 1 && tw(s.slice(0, n).trimEnd() + '…', z) > w) n--;
  return s.slice(0, n).trimEnd() + '…';
};
const tip = (s) => ` data-tip="${esc(s)}"`;
const by = (rows, k) => {
  const m = new Map();
  rows.forEach((r) => {
    if (!m.has(r[k])) m.set(r[k], []);
    m.get(r[k]).push(r);
  });
  return m;
};
const sum = (rows, k) => rows.reduce((s, r) => s + (r[k] ?? 0), 0);
const wavg = (rows, k, w) => {
  const q = rows.filter((r) => r[k] != null && r[w] != null),
    b = sum(q, w);
  return b ? q.reduce((s, r) => s + r[k] * r[w], 0) / b : 0;
};
const nice = (m) => {
  const p = Math.pow(10, Math.floor(Math.log10(m)));
  return [1, 2, 2.5, 5, 10].map((x) => x * p).find((x) => x >= m);
};
const line = (pts) => pts.map((p, i) => (i ? 'L' : 'M') + f1(p[0]) + ' ' + f1(p[1])).join('');
const smooth = (pts) =>
  pts
    .map((p, i) =>
      i ? `C${f1((pts[i - 1][0] + p[0]) / 2)} ${f1(pts[i - 1][1])} ${f1((pts[i - 1][0] + p[0]) / 2)} ${f1(p[1])} ${f1(p[0])} ${f1(p[1])}` : `M${f1(p[0])} ${f1(p[1])}`,
    )
    .join('');
/** A smooth line that never swings past its own points. */
const mono = (p) => {
  const n = p.length,
    h = [],
    q = [],
    t = [];
  if (n < 3) return line(p);
  for (let i = 0; i < n - 1; i++) {
    h[i] = p[i + 1][0] - p[i][0];
    q[i] = (p[i + 1][1] - p[i][1]) / h[i];
  }
  t[0] = q[0];
  t[n - 1] = q[n - 2];
  for (let i = 1; i < n - 1; i++) t[i] = q[i - 1] * q[i] <= 0 ? 0 : 2 / (1 / q[i - 1] + 1 / q[i]);
  return p
    .map((a, i) =>
      i
        ? `C${f1(p[i - 1][0] + h[i - 1] / 3)} ${f1(p[i - 1][1] + (t[i - 1] * h[i - 1]) / 3)} ${f1(a[0] - h[i - 1] / 3)} ${f1(a[1] - (t[i] * h[i - 1]) / 3)} ${f1(a[0])} ${f1(a[1])}`
        : `M${f1(a[0])} ${f1(a[1])}`,
    )
    .join('');
};
const day = (iso) => {
  const [y, m, d] = iso.split('-').map(Number);
  return new Date(y, m - 1, d);
};
const MON = ['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun', 'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec'];
const DAYS = ['Sunday', 'Monday', 'Tuesday', 'Wednesday', 'Thursday', 'Friday', 'Saturday'];
const iso = (d) => `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`;
const dm = (s) => {
  const d = day(s);
  return d.getDate() + ' ' + MON[d.getMonth()];
};
const my = (s) => {
  const d = day(s);
  return MON[d.getMonth()] + ' ' + d.getFullYear();
};
const mix = (a, b, t) => {
  const h = (x) => [1, 3, 5].map((i) => parseInt(x.slice(i, i + 2), 16)),
    p = h(a),
    q = h(b);
  return (
    '#' +
    p
      .map((v, i) =>
        Math.round(v + (q[i] - v) * t)
          .toString(16)
          .padStart(2, '0'),
      )
      .join('')
  );
};
const ramp = (seq, t) => {
  t = Math.max(0, Math.min(0.9999, t)) * (seq.length - 1);
  const i = Math.floor(t);
  return mix(seq[i], seq[i + 1], t - i);
};
const key = (x, y, items, P) =>
  items
    .map(([c, l]) => {
      const s = `<rect x="${f1(x)}" y="${y - 8}" width="9" height="9" rx="2.5" fill="${c}"/>` + T(x + 14, y, l, { c: P.ink2 });
      x += 30 + width(l, 11);
      return s;
    })
    .join('');
let uid = 0;
const gid = () => 'dg' + ++uid;
const pt = (x, y, r, a) => f1(x + r * Math.cos(a)) + ' ' + f1(y + r * Math.sin(a));
const wedge = (x, y, r0, r1, a, b) => {
  const o = b - a > 3.14159 ? 1 : 0;
  return `M${pt(x, y, r0, a)}L${pt(x, y, r1, a)}A${f1(r1)} ${f1(r1)} 0 ${o} 1 ${pt(x, y, r1, b)}L${pt(x, y, r0, b)}A${f1(r0)} ${f1(r0)} 0 ${o} 0 ${pt(x, y, r0, a)}Z`;
};
/** Tiles as square as they can be, each as large as its value. */
const squarify = (q, x, y, w, h) => {
  const out = [],
    tot = q.reduce((s, i) => s + i.v, 0),
    it = q.map((i) => ({ ...i, a: (i.v / tot) * w * h })),
    worst = (r, L) => {
      const s = r.reduce((a, b) => a + b.a, 0);
      return Math.max(...r.map((i) => Math.max((L * L * i.a) / s / s, (s * s) / L / L / i.a)));
    };
  let k = 0;
  while (k < it.length) {
    const L = Math.min(w, h),
      r = [it[k]];
    let j = k + 1;
    while (j < it.length && worst([...r, it[j]], L) <= worst(r, L)) r.push(it[j++]);
    const t = r.reduce((a, b) => a + b.a, 0) / L;
    let p = 0;
    r.forEach((i) => {
      const l = i.a / t;
      out.push(w >= h ? { ...i, x, y: y + p, w: t, h: l } : { ...i, x: x + p, y, w: l, h: t });
      p += l;
    });
    if (w >= h) {
      x += t;
      w -= t;
    } else {
      y += t;
      h -= t;
    }
    k = j;
  }
  return out;
};

// ---- words that fit any table ----
/** A column name inside a sentence: "Interest Rate" becomes "interest rate", "LCR" stays. */
const low = (s) => s.replace(/\b[A-Z][a-z]+\b/g, (w) => w.toLowerCase());
/** A value inside a sentence. It may be a name ("Khulna", "Bangladesh Bank"), so only plain words are changed: "Term deposits", "Loans". */
const lowv = (s) => (/^[A-Z][a-z]+( [a-z]+)+$/.test(s) || /^[A-Z][a-z]+s$/.test(s) ? s.charAt(0).toLowerCase() + s.slice(1) : s);
const cap = (s) => s.charAt(0).toUpperCase() + s.slice(1);
const many = (n, one) => `${n} ${one}${n === 1 ? '' : 's'}`;
/** The time between two dates, for "grew 5% in a year". */
const span = (a, b) => {
  const d = Math.round((day(b) - day(a)) / 864e5),
    m = Math.round(d / 30.44);
  return d < 1 ? 'on one date' : m === 12 ? 'in a year' : m >= 24 && m % 12 === 0 ? `in ${m / 12} years` : m >= 2 ? `in ${m} months` : `in ${many(d, 'day')}`;
};
/** What one step of a list of dates is. */
const pace = (ds) => {
  const g = ds
      .slice(1)
      .map((d, i) => Math.round((day(d) - day(ds[i])) / 864e5))
      .sort((a, b) => a - b),
    m = g[g.length >> 1] ?? 0;
  return m >= 1 && m <= 3 ? 'day' : m === 7 ? 'week' : m >= 28 && m <= 31 ? 'month' : 'date';
};
const dateText = (d, p) => (p === 'month' ? my(d) : (p === 'week' ? 'Week of ' : '') + dm(d) + ' ' + d.slice(0, 4));
/** The groups past the largest `most` put together as "Other", so that nothing is dropped. */
const fold = (rows, k, v, most) => {
  const g = [...by(rows, k)].map(([n, z]) => [n, sum(z, v)]).sort((a, b) => b[1] - a[1]);
  if (g.length <= most) return rows;
  const keep = new Set(g.slice(0, most - 1).map((x) => x[0]));
  return rows.map((r) => (keep.has(r[k]) ? r : { ...r, [k]: 'Other' }));
};
/** The change from `a` to `b` in percent, or nothing when there was none before. */
const grew = (a, b) => (a > 0 ? (b / a - 1) * 100 : null);
const grown = (g) => (g == null ? 'new' : (g < 0 ? '−' : '+') + Math.abs(g).toFixed(1) + '%');
/** Of two sides, the one that is money going out (deposits, liabilities) comes first. */
const sidesOf = (rows, k) => {
  const s = [...new Set(rows.map((x) => x[k]))].sort();
  if (s.length !== 2) fail(`"${N[k]}" must hold exactly two different values, and it has ${s.length}. Pick a column such as deposits and loans.`);
  const out = (x) => /deposit|liabilit|payable|borrow|owe|out|paid|expense|cost|debit|short|sell/i.test(x);
  return out(s[1]) && !out(s[0]) ? [s[1], s[0]] : s;
};
const twoDates = (ds) => {
  if (ds.length < 2) fail(`"${N.d}" has one date only. This design compares dates, so it needs at least two.`);
};
const lookLike = (v, k) => (PCT[k] ? pc(v) : fig(v, k));

/** Classes from best to worst: the known names first, otherwise by their letters. The design says the order it used. */
const grades = (names) => {
  const known = [/^(standard|std|normal|good|pass)/i, /special|sma|watch/i, /^(sub|ss)/i, /doubt|^df/i, /bad|loss|^bl/i],
    rank = (n) => known.findIndex((k) => k.test(n));
  return names.every((n) => rank(n) >= 0) ? [...names].sort((a, b) => rank(a) - rank(b)) : [...names].sort((a, b) => (a < b ? -1 : a > b ? 1 : 0));
};

/** A rate by date: its highest, lowest, average and last. */
const rateCalc = (rows, r) => {
  const q = rows.map((x) => [x[r.d], x[r.v]]).sort((a, b) => (a[0] < b[0] ? -1 : 1));
  if (q.length < 3) fail(`"${N[r.d]}" has fewer than three dates.`);
  const hi = q.reduce((m, x) => (x[1] > m[1] ? x : m)),
    lo = q.reduce((m, x) => (x[1] < m[1] ? x : m)),
    av = q.reduce((s, x) => s + x[1], 0) / q.length;
  return { q, hi, lo, av, z: q.at(-1), p: pace(q.map((x) => x[0])) };
};
/* Maturity wall */
D.wall = {
  calc(rows, r) {
    const sides = sidesOf(rows, r.side),
      g = by(rows, r.t);
    let cum = 0;
    const b = [...g.keys()].map((k) => {
      const q = g.get(k),
        dn = sum(
          q.filter((x) => x[r.side] === sides[0]),
          r.v,
        ),
        up = sum(
          q.filter((x) => x[r.side] === sides[1]),
          r.v,
        );
      cum += up - dn;
      return { k, up, dn, gap: up - dn, cum };
    });
    const w = b.reduce((m, x) => (x.cum < m.cum ? x : m));
    return {
      b,
      sides,
      w,
      say: w.cum < 0 ? `The running gap is deepest at ${w.k}: ${cr(w.cum)}` : `${sides[1]} cover ${lowv(sides[0])} in every step`,
      sub: `${sides[1]} above the line, ${lowv(sides[0])} below, by time left. The dark line is the running gap.`,
    };
  },
  draw(d, W, H, P, m) {
    const l = m ? 6 : 12,
      t = m ? 8 : 34,
      bt = m ? 8 : 30,
      n = d.b.length,
      mx = Math.max(...d.b.flatMap((x) => [x.up, x.dn, Math.abs(x.cum)])) * 1.14,
      y0 = t + (H - t - bt) / 2,
      k = (H - t - bt) / 2 / mx,
      bw = (W - 2 * l) / n,
      g = bw * 0.13;
    let s = '';
    const x = (i) => l + i * bw + bw / 2;
    d.b.forEach((b, i) => {
      const on = b === d.w,
        X = l + i * bw + g,
        w = bw - 2 * g;
      if (on) s += `<rect x="${f1(l + i * bw + 2)}" y="${t - 6}" width="${f1(bw - 4)}" height="${f1(H - t - bt + 12)}" rx="8" fill="${P.bad}" opacity=".09"/>`;
      s += `<rect x="${f1(X)}" y="${f1(y0 - b.up * k)}" width="${f1(w)}" height="${f1(Math.max(0, b.up * k - 1))}" rx="4" fill="${P.s[1]}"${tip(`${b.k} · ${d.sides[1]} ${cr(b.up)}`)}/><rect x="${f1(X)}" y="${f1(y0 + 1)}" width="${f1(w)}" height="${f1(b.dn * k)}" rx="4" fill="${P.s[0]}"${tip(`${b.k} · ${d.sides[0]} ${cr(b.dn)}`)}/>`;
      if (!m)
        s +=
          (b.up
            ? b.up * k > 24
              ? T(x(i), y0 - b.up * k + 16, num(b.up), { c: P.bg, a: 'middle', w: 600 })
              : T(x(i), y0 - b.up * k - 6, num(b.up), { c: P.ink2, a: 'middle' })
            : '') +
          (b.dn ? (b.dn * k > 24 ? T(X + 8, y0 + 17, num(b.dn), { c: P.on, w: 600 }) : T(X + 8, y0 + b.dn * k + 14, num(b.dn), { c: P.ink2 })) : '') +
          T(x(i), H - 8, cut(b.k, bw - 2, 11.5), { c: P.ink, a: 'middle', w: on ? 700 : 500, s: 11.5 });
    });
    const pts = d.b.map((b, i) => [x(i), y0 - b.cum * k]);
    s += `<path d="${line(pts)}" fill="none" stroke="${P.bg}" stroke-width="${m ? 4 : 6}"/><path d="${line(pts)}" fill="none" stroke="${P.ink}" stroke-width="${m ? 1.6 : 2.4}"/>`;
    pts.forEach((p, i) => {
      const b = d.b[i],
        on = b === d.w;
      s += `<circle cx="${f1(p[0])}" cy="${f1(p[1])}" r="${m ? 2.4 : on ? 6 : 4.5}" fill="${on ? P.bad : P.ink}" stroke="${P.bg}" stroke-width="${m ? 1 : 2}"${tip(`${b.k} · running gap ${cr(b.cum)}`)}/>`;
      if (!m) {
        const lab = sg(b.cum),
          lw = tw(lab) + 10,
          lx = p[0] + 9 + lw > W ? p[0] - 9 - lw : p[0] + 9;
        s +=
          `<rect x="${f1(lx)}" y="${f1(p[1] - 9)}" width="${lw}" height="18" rx="9" fill="${on ? P.bad : P.bg}"${on ? '' : ` stroke="${P.grid}"`}/>` +
          T(lx + lw / 2, p[1] + 4, lab, { a: 'middle', w: 700, c: on ? P.bg : P.ink });
      }
    });
    if (!m)
      s += key(
        l,
        14,
        [
          [P.s[1], d.sides[1]],
          [P.s[0], d.sides[0]],
          [P.ink, 'Running gap'],
        ],
        P,
      );
    return s;
  },
};

/* Cash runway */
D.runway = {
  calc(rows, r) {
    const L = [...by(rows, r.g)]
      .map(([k, q]) => {
        q = [...q].sort((a, b) => a[r.x] - b[r.x]);
        let z = null;
        for (let i = 1; i < q.length; i++)
          if (q[i][r.v] < 0 && q[i - 1][r.v] >= 0) {
            const a = q[i - 1],
              b = q[i];
            z = a[r.x] + ((b[r.x] - a[r.x]) * a[r.v]) / (a[r.v] - b[r.v]);
            break;
          }
        return { k, p: q.map((x) => [x[r.x], x[r.v]]), z };
      })
      .sort((a, b) => a.p.at(-1)[1] - b.p.at(-1)[1]);
    if (L.every((q) => q.p.length < 2)) fail(`"${N[r.x]}" has one step only, and a line needs two.`);
    if (L.length > 8) fail(`"${N[r.g]}" has ${L.length} different values, too many lines to tell apart. Pick one with 8 or fewer.`);
    const w = L.reduce((m, x) => ((x.z ?? 1e9) < (m.z ?? 1e9) ? x : m)),
      n = w.z == null ? null : Math.floor(w.z),
      un = (/day|week|month|quarter|year/i.exec(N[r.x])?.[0] ?? 'step').toLowerCase();
    L.splice(L.indexOf(w), 1);
    L.unshift(w);
    if (!L.some((q) => q.p.some((p) => p[1] > 0))) fail(`"${N[r.v]}" is never above zero, so there is nothing to run out.`);
    return {
      L,
      w,
      n,
      un,
      say: n == null ? `${N[r.v]} never runs out` : `In “${w.k}”, ${low(N[r.v])} lasts ${many(n, un)}`,
      sub: `${N[r.v]} by ${low(N[r.x])}. The filled line is “${w.k}”.`,
    };
  },
  draw(d, W, H, P, m) {
    const l = m ? 4 : 44,
      rr = m ? 4 : 92,
      t = m ? 8 : 16,
      b = m ? 6 : 28,
      all = d.L.flatMap((x) => x.p),
      x1 = Math.max(...all.map((p) => p[0])),
      hi = Math.max(...all.map((p) => p[1])) * 1.04,
      lo = Math.min(0, ...all.map((p) => p[1])) * 1.08,
      X = (v) => l + (v / x1) * (W - l - rr),
      Y = (v) => t + ((hi - v) / (hi - lo)) * (H - t - b),
      a = gid(),
      c = gid(),
      w = d.w;
    let s = '';
    s += `<defs><linearGradient id="${a}" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="${P.s[0]}" stop-opacity=".62"/><stop offset="1" stop-color="${P.s[0]}" stop-opacity=".08"/></linearGradient><clipPath id="${c}a"><rect x="0" y="0" width="${W}" height="${f1(Y(0))}"/></clipPath><clipPath id="${c}b"><rect x="0" y="${f1(Y(0))}" width="${W}" height="${H}"/></clipPath></defs>`;
    if (!m) {
      const st = nice(hi / 3.2);
      for (let v = Math.ceil(lo / st) * st; v <= hi; v += st)
        s += `<path d="M${l} ${f1(Y(v))}H${W - rr}" stroke="${P.grid}"/>` + T(l - 8, Y(v) + 4, num(v).replace('.0', ''), { c: P.mut, a: 'end' });
      const sx = x1 === 90 ? 15 : Math.max(1, nice(x1 / 6));
      for (let v = 0; v <= x1; v += sx) s += T(X(v), H - 8, v ? cap(d.un) + ' ' + v : 'Start', { c: P.mut, a: 'middle' });
    }
    const pts = w.p.map((p) => [X(p[0]), Y(p[1])]),
      ar = line(pts) + `L${f1(X(x1))} ${f1(Y(0))}L${f1(X(0))} ${f1(Y(0))}Z`;
    s += `<path d="${ar}" fill="url(#${a})" clip-path="url(#${c}a)"/><path d="${ar}" fill="${P.bad}" opacity=".8" clip-path="url(#${c}b)"/>`;
    d.L.slice(1).forEach((q) => {
      s += `<path d="${line(q.p.map((p) => [X(p[0]), Y(p[1])]))}" fill="none" stroke="${P.mut}" stroke-width="${m ? 1.2 : 1.6}" stroke-dasharray="${m ? '3 3' : '5 4'}"/>`;
      if (!m) s += T(X(x1) + 8, Y(q.p.at(-1)[1]) + 4, cut(q.k, 82), { c: P.ink2 });
    });
    s += `<path d="${line(pts)}" fill="none" stroke="${P.ink}" stroke-width="${m ? 1.8 : 2.6}"/><path d="M${l} ${f1(Y(0))}H${W - rr}" stroke="${P.ink}" stroke-width="1.2"/>`;
    if (!m) {
      s += T(X(x1) + 8, Y(w.p.at(-1)[1]) + 4, cut(w.k, 82), { c: P.ink, w: 700 });
      w.p.forEach(
        (p) =>
          (s += `<rect x="${f1(X(p[0]) - 5)}" y="${t}" width="10" height="${H - t - b}" fill="transparent"${tip(
            cap(d.un) +
              ' ' +
              p[0] +
              ' · ' +
              d.L.map((q) => [q.k, q.p.find((z) => z[0] === p[0])])
                .filter((q) => q[1])
                .map((q) => `${q[0]} ${cr(q[1][1])}`)
                .join(' · '),
          )}/>`),
      );
    }
    if (d.n != null) {
      const zx = X(w.z),
        zy = Y(0);
      s += `<circle cx="${f1(zx)}" cy="${f1(zy)}" r="${m ? 3.5 : 7}" fill="${P.bad}" stroke="${P.bg}" stroke-width="${m ? 1.4 : 2.5}"/>`;
      s += m
        ? T(zx + 5, zy - 9, d.n, { c: P.ink, w: 800, s: 21, halo: P.bg })
        : `<path d="M${f1(zx)} ${f1(zy - 11)}V${f1(Y(hi * 0.74))}" stroke="${P.ink}" stroke-dasharray="2 3"/>` +
          T(zx + 10, Y(hi * 0.74) + 22, many(d.n, d.un), { c: P.ink, w: 800, s: Math.min(44, W / 15), halo: P.bg }) +
          T(zx + 11, Y(hi * 0.74) + 40, 'until it runs out', { c: P.ink2, s: 12, halo: P.bg });
    }
    return s;
  },
};

/* Cash calendar */
D.calendar = {
  calc(rows, r) {
    const yr = rows.reduce((m, x) => (x[r.d] > m ? x[r.d] : m), '').slice(0, 4),
      q = rows.filter((x) => x[r.d].slice(0, 4) === yr).sort((a, b) => (a[r.d] < b[r.d] ? -1 : 1)),
      past = rows.length - q.length,
      wide = q.some((x) => day(x[r.d]).getDay() > 4),
      neg = q.filter((x) => x[r.v] < 0),
      w = q.reduce((m, x) => (x[r.v] < m[r.v] ? x : m)),
      top = [...q].sort((a, b) => a[r.v] - b[r.v]).slice(0, 3);
    const mo = Array(12).fill(0);
    q.forEach((x) => (mo[+x[r.d].slice(5, 7) - 1] += x[r.v]));
    return {
      q: q.map((x) => [x[r.d], x[r.v]]),
      top: top.map((x) => x[r.d]),
      mo,
      rows: wide ? 7 : 5,
      yr: +yr,
      two: neg.length > 0,
      say: neg.length
        ? `${N[r.v]} was below zero on ${neg.length} of ${q.length} days. ${dm(w[r.d])} was the worst: ${cr(w[r.v])}`
        : ((x) => `${dm(x[r.d])} was the biggest day: ${cr(x[r.v])}`)(q.reduce((m, x) => (x[r.v] > m[r.v] ? x : m))),
      sub: `One square is one day of ${yr}. The three lowest days are outlined.${past ? ` Earlier years are not drawn (${many(past, 'day')}).` : ''}`,
    };
  },
  draw(d, W, H, P, m) {
    const L = m ? 2 : 34,
      tp = m ? 4 : 22,
      bot = m ? 2 : 40,
      half = [[], []];
    d.q.forEach((x) => half[+x[0].slice(5, 7) > 6 ? 1 : 0].push(x));
    const gapy = m ? 8 : 34,
      c = Math.min((W - L) / 27.2, (H - tp - bot - gapy) / (2 * d.rows)),
      off = m ? (W - 27 * c) / 2 : L,
      mx = Math.max(...d.q.map((x) => Math.abs(x[1])));
    let s = '';
    const col = (v) => (d.two ? (v < 0 ? mix(P.land, P.bad, Math.pow(-v / mx, 0.62)) : mix(P.land, P.s[0], Math.pow(v / mx, 0.62))) : ramp(P.seq, v / mx));
    half.forEach((q, h) => {
      if (!q.length) return;
      const st = new Date(d.yr, h * 6, 1),
        sd = new Date(st);
      sd.setDate(1 - st.getDay());
      const y0 = tp + h * (d.rows * c + gapy);
      let lm = -1;
      q.forEach(([iso, v]) => {
        const D = day(iso),
          wk = Math.floor(Math.round((D - sd) / 864e5) / 7),
          x = off + wk * c,
          y = y0 + D.getDay() * c,
          on = d.top.includes(iso);
        s += `<rect x="${f1(x + 1)}" y="${f1(y + 1)}" width="${f1(c - 2)}" height="${f1(c - 2)}" rx="${m ? 1.5 : 4}" fill="${col(v)}"${on ? ` stroke="${P.ink}" stroke-width="${m ? 1.4 : 2.4}"` : ''}${tip(dm(iso) + ' · ' + cr(v))}/>`;
        if (!m && D.getMonth() !== lm) {
          lm = D.getMonth();
          s +=
            T(x + 2 + (D.getDay() > 0 && D.getDate() < 5 ? c * 0.15 : 0), y0 - 8, MON[lm], { c: P.ink, w: 600, s: 11.5 }) +
            (c < 17 ? '' : T(x + 2 + tw(MON[lm]) + 12, y0 - 8, sg(d.mo[lm]), { c: d.mo[lm] < 0 ? P.bad : P.mut, s: 11 }));
        }
      });
      if (!m) ['Sun', '', 'Tue', '', 'Thu', '', 'Sat'].slice(0, d.rows).forEach((n, i) => (s += T(0, y0 + i * c + c / 2 + 4, n, { c: P.mut, s: 10.5 })));
    });
    if (!m) {
      const y = H - 14,
        ww = 15;
      if (d.two) {
        s += T(L, y + 9, 'Below zero', { c: P.mut });
        [-1, -0.5, -0.15, 0, 0.15, 0.5, 1].forEach((v, i) => (s += `<rect x="${L + 62 + i * ww}" y="${y}" width="${ww - 2}" height="11" rx="2.5" fill="${col(v * mx)}"/>`));
        s += T(L + 62 + 7 * ww + 6, y + 9, 'Above zero', { c: P.mut });
      }
    }
    return s;
  },
};

/* Maturity clock */
D.clock = {
  calc(rows, r) {
    const q = [...by(rows, r.t)]
        .map(([k, z]) => ({ k: my(k), v: sum(z, r.v), o: k }))
        .sort((a, b) => (a.o < b.o ? -1 : 1))
        .slice(0, 12),
      w = q.reduce((m, x) => (x.v > m.v ? x : m)),
      tot = q.reduce((s, x) => s + x.v, 0);
    return {
      q,
      w,
      tot,
      say: `${w.k} is the biggest month: ${cr(w.v)}`,
      sub: `${N[r.v]} by ${low(N[r.t])}, ${q.length < 2 ? 'one month' : `${q.length} months`} from ${q[0].k}, read like a clock.`,
    };
  },
  draw(d, W, H, P, m) {
    const R = Math.min(W, H) / 2 - (m ? 6 : 34),
      cx = m ? W / 2 : Math.max(W * 0.5, R + 40),
      cy = H / 2,
      r0 = R * 0.34,
      n = d.q.length,
      mx = d.w.v,
      a = (i) => (i / n) * 6.28319 - 1.5708,
      rr = (v) => r0 + (v / mx) * (R - r0),
      pt = (r, t) => f1(cx + r * Math.cos(t)) + ' ' + f1(cy + r * Math.sin(t));
    let s = '';
    [0.5, 1].forEach((f) => (s += `<circle cx="${cx}" cy="${cy}" r="${f1(rr(mx * f))}" fill="none" stroke="${P.grid}"${f < 1 ? ' stroke-dasharray="3 4"' : ''}/>`));
    d.q.forEach((q, i) => {
      const g = 0.035,
        t0 = a(i) + g,
        t1 = a(i + 1) - g,
        r = rr(q.v),
        on = q === d.w,
        tm = (t0 + t1) / 2;
      s += `<path d="M${pt(r0, t0)}L${pt(r, t0)}A${f1(r)} ${f1(r)} 0 0 1 ${pt(r, t1)}L${pt(r0, t1)}A${f1(r0)} ${f1(r0)} 0 0 0 ${pt(r0, t0)}Z" fill="${on ? P.hi : P.s[0]}"${on ? '' : ` opacity="${f1(0.55 + (0.45 * q.v) / mx)}"`} stroke-linejoin="round"${tip(q.k + ' · ' + cr(q.v))}/>`;
      if (!m) {
        const c = Math.cos(tm),
          S = Math.sin(tm),
          an = c > 0.3 ? 'start' : c < -0.3 ? 'end' : 'middle',
          X = cx + (R + 12) * c,
          Y = cy + (R + 14) * S + 1;
        s += T(X, Y - 1, q.k.slice(0, 3), { c: P.ink, w: on ? 700 : 600, s: 12, a: an }) + T(X, Y + 11, num(q.v), { c: on ? P.ink : P.mut, a: an, w: on ? 700 : 400 });
      }
    });
    s += m
      ? ''
      : T(cx, cy - 3, num(d.tot), { c: P.ink, w: 800, s: Math.max(18, R * 0.155), a: 'middle' }) +
        T(cx, cy + 14, r0 > 42 ? `${U} in ${many(d.q.length, 'month')}`.trim() : U, { c: P.mut, a: 'middle', s: 11 });
    return s;
  },
};

/* Rate ridges */
D.ridges = {
  calc(rows, r) {
    const all = by(rows, r.g).size,
      top = new Set(
        [...by(rows, r.g)]
          .map(([k, q]) => [k, sum(q, r.v)])
          .filter((x) => x[1] > 0)
          .sort((a, b) => b[1] - a[1])
          .slice(0, 12)
          .map((x) => x[0]),
      );
    rows = rows.filter((x) => top.has(x[r.g]));
    if (!rows.length) fail(`"${N[r.v]}" adds up to nothing here.`);
    const lo = rows.reduce((m, x) => Math.min(m, x[r.r]), 1e9),
      hi = rows.reduce((m, x) => Math.max(m, x[r.r]), -1e9),
      wd = Math.max(0.02, (hi - lo) / 50),
      x0 = lo - 4 * wd,
      x1 = hi + 4 * wd,
      G = [...by(rows, r.g)]
        .map(([k, q]) => {
          const tot = sum(q, r.v),
            c = [];
          for (let i = 0; i <= 120; i++) {
            const x = x0 + ((x1 - x0) * i) / 120;
            c.push(q.reduce((s, z) => s + z[r.v] * Math.exp(-(((x - z[r.r]) / wd) ** 2) / 2), 0) / tot);
          }
          return { k, c, m: wavg(q, r.r, r.v), tot };
        })
        .sort((a, b) => a.m - b.m),
      pk = Math.max(...G.flatMap((g) => g.c));
    const a = G[0],
      b = G.at(-1);
    return {
      G,
      x0,
      x1,
      pk,
      say: G.length > 1 ? `From ${pc(a.m)} on ${a.k} to ${pc(b.m)} on ${b.k}` : `${a.k} averages ${pc(a.m)}`,
      sub: `A tall ridge means much of ${low(N[r.v])} has that ${low(N[r.r])}. The mark is the average, weighted by ${low(N[r.v])}.${all > 12 ? ` The 12 largest of ${all} are drawn.` : ''}`,
    };
  },
  draw(d, W, H, P, m) {
    const l = m ? 4 : 112,
      rr = m ? 4 : 52,
      b = m ? 4 : 24,
      n = d.G.length,
      // how many steps the first line stands down: two, or as many as the ridges need to keep their tops (2.3 steps is the tallest)
      up = Math.max(2, ...d.G.map((q, i) => (Math.max(...q.c) / d.pk) * 2.3 + 0.08 - i)),
      st = (H - b) / (n - 0.6 + up),
      hh = st * 2.3,
      X = (v) => l + ((v - d.x0) / (d.x1 - d.x0)) * (W - l - rr),
      g = gid();
    let s = `<defs><linearGradient id="${g}" gradientUnits="userSpaceOnUse" x1="${l}" x2="${W - rr}" y1="0" y2="0">${[1, 2, 3, 4].map((i, j) => `<stop offset="${j / 3}" stop-color="${P.seq[i]}"/>`).join('')}</linearGradient></defs>`;
    const sv = nice((d.x1 - d.x0) / 10);
    if (!m)
      for (let v = Math.ceil(d.x0 / sv) * sv; v <= d.x1; v += sv)
        s += `<path d="M${f1(X(v))} 8V${H - b}" stroke="${P.grid}"/>` + T(X(v), H - 7, +v.toFixed(2) + '%', { c: P.mut, a: 'middle' });
    d.G.forEach((q, i) => {
      const y = st * (i + up),
        p = q.c.map((v, j) => [l + (j / 120) * (W - l - rr), y - (v / d.pk) * hh]),
        k = Math.round(((q.m - d.x0) / (d.x1 - d.x0)) * 120),
        top = y - (q.c[k] / d.pk) * hh;
      s += `<path d="M${l} ${f1(y)}${line(p).replace('M', 'L')}L${W - rr} ${f1(y)}Z" fill="url(#${g})" fill-opacity=".9"${tip(`${q.k} · average ${pc(q.m)} on ${cr(q.tot)}`)}/><path d="${line(p)}" fill="none" stroke="${P.bg}" stroke-width="${m ? 1.2 : 2}"/><path d="M${f1(X(q.m))} ${f1(y)}V${f1(top)}" stroke="${P.bg}" stroke-width="${m ? 1 : 1.8}"/>`;
      if (!m) s += T(l - 10, y - 2, cut(q.k, l - 12, 11.5), { c: P.ink, a: 'end', w: 600, s: 11.5 }) + T(W - rr + 8, y - 2, pc(q.m), { c: P.ink2, s: 11.5 });
    });
    return s;
  },
};

/* Rate bubbles */
D.swarm = {
  calc(rows, r) {
    const some = rows.filter((x) => !x._n),
      G = [...by(rows, r.c)].map(([k, q]) => ({ k, m: wavg(q, r.r, r.v), t: sum(q, r.v) })).sort((a, b) => b.t - a.t),
      top = G.slice(0, 5)
        .map((x) => x.k)
        .sort(),
      M = G.filter((x) => top.includes(x.k)).sort((a, b) => a.m - b.m),
      lo = M[0],
      hi = M.at(-1);
    return {
      q: some.map((x) => ({ x: x[r.r], v: x[r.v], c: top.indexOf(x[r.c]), g: x[r.c], n: x[r.n] })).sort((a, b) => b.v - a.v),
      top,
      M,
      say: M.length > 1 ? `The spread between ${lowv(lo.k)} and ${lowv(hi.k)} is ${(hi.m - lo.m).toFixed(2)} points` : `${lo.k} averages ${pc(lo.m)}`,
      sub: `A bubble is one ${low(N[r.n])}, sized by ${low(N[r.v])}. The lines are averages weighted by it.${rows.length > some.length ? ` The ${commas(String(some.length))} largest are drawn, the averages hold all.` : ''}`,
    };
  },
  draw(d, W, H, P, m) {
    const l = m ? 4 : 14,
      t = m ? 4 : 46,
      b = m ? 4 : 26,
      x0 = Math.min(...d.q.map((q) => q.x)) - 0.3,
      x1 = Math.max(...d.q.map((q) => q.x)) + 0.3,
      X = (v) => l + ((v - x0) / (x1 - x0)) * (W - 2 * l),
      cy = t + (H - t - b) / 2,
      vx = d.q[0].v;
    let k = Math.sqrt(((W - 2 * l) * (H - t - b) * 0.3) / (3.1416 * d.q.reduce((s, q) => s + q.v, 0))),
      pl,
      s = '';
    // smaller until all of them are inside; the smallest bubbles shrink too once the large ones have not made room enough
    for (let go = 0; go < 24; go++) {
      pl = [];
      let out = 0;
      const few = go < 7 ? 1 : Math.pow(0.86, go - 6),
        gr = (m ? 0.5 : 1) * few;
      for (const q of d.q) {
        const r = Math.max((m ? 0.8 : 1.8) * few, k * Math.sqrt(q.v)),
          x = X(q.x),
          near = pl.filter((p) => Math.abs(p[0] - x) < p[2] + r + gr),
          c = [cy];
        near.forEach((p) => {
          const h = Math.sqrt(Math.max(0, (p[2] + r + gr) ** 2 - (p[0] - x) ** 2)) + 0.01;
          c.push(p[1] - h, p[1] + h);
        });
        c.sort((a, z) => Math.abs(a - cy) - Math.abs(z - cy));
        const y = c.find((y) => near.every((p) => (p[0] - x) ** 2 + (p[1] - y) ** 2 >= (p[2] + r + gr) ** 2 - 0.1)) ?? cy;
        pl.push([x, y, r, q]);
        if (y - r < t || y + r > H - b || x - r < 0 || x + r > W) out++;
      }
      if (!out) break;
      k *= 0.86;
    }
    const sv = nice((x1 - x0) / 10);
    if (!m)
      for (let v = Math.ceil(x0 / sv) * sv; v <= x1; v += sv)
        s += `<path d="M${f1(X(v))} ${t}V${H - b}" stroke="${P.grid}"/>` + T(X(v), H - 8, +v.toFixed(2) + '%', { c: P.mut, a: 'middle' });
    pl.forEach(
      ([x, y, r, q]) =>
        (s += `<circle cx="${f1(x)}" cy="${f1(y)}" r="${f1(r)}" fill="${q.c < 0 ? P.soft : P.s[q.c]}" fill-opacity=".86"${tip(`${q.n} · ${q.g} · ${pc(q.x)} · ${cr(q.v)}`)}/>`),
    );
    if (!m)
      d.M.forEach((g, i) => {
        const x = X(g.m),
          y = i % 2 && d.M.length > 2 ? 26 : 12,
          c = P.s[d.top.indexOf(g.k)],
          lab = `${g.k} ${pc(g.m)}`;
        s +=
          `<path d="M${f1(x)} ${y + 6}V${H - b}" stroke="${P.ink}" stroke-width="1.4" stroke-dasharray="4 3"/><circle cx="${f1(x - tw(lab, 12) / 2 - 9)}" cy="${y - 4}" r="4.5" fill="${c}"/>` +
          T(x, y, lab, { c: P.ink, w: 700, s: 12, a: 'middle' });
      });
    return s;
  },
};

/* Fading yield curves */
D.curves = {
  calc(rows, r) {
    const dates = by(rows, r.d);
    twoDates([...dates.keys()]);
    const ten = [...by(rows, r.t)].filter(([, q]) => q.length === dates.size).map((x) => x[0]);
    if (ten.length < 2) fail(`Fewer than two values of "${N[r.t]}" are there on every date, so no line can be drawn.`);
    const L = [...by(rows, r.d)].sort((a, b) => (a[0] < b[0] ? -1 : 1)).map(([k, q]) => ({ k, p: ten.map((t) => q.find((x) => x[r.t] === t)?.[r.r]) })),
      a = L[0],
      z = L.at(-1),
      df = z.p.map((v, i) => v - a.p[i]),
      i = df.reduce((m, v, j) => (Math.abs(v) > Math.abs(df[m]) ? j : m), 0),
      inv = z.p[0] > z.p.at(-1);
    return {
      ten,
      L,
      df,
      i,
      dt: (s) => (a.k.slice(0, 7) === z.k.slice(0, 7) ? dm(s) : my(s)),
      say: `${ten[i]} moved most: ${df[i] > 0 ? 'up' : 'down'} ${Math.abs(df[i]).toFixed(2)} points ${span(a.k, z.k)}${inv ? ', and the curve now slopes down' : ''}`,
      sub: `One line per date, older ones fading out. ${dm(z.k)} ${z.k.slice(0, 4)} is in full colour.`,
    };
  },
  draw(d, W, H, P, m) {
    const l = m ? 6 : 40,
      rr = m ? 6 : 74,
      t = m ? 10 : 18,
      b = m ? 8 : 28,
      all = d.L.flatMap((x) => x.p),
      lo = Math.min(...all) - 0.15,
      hi = Math.max(...all) + 0.15,
      X = (i) => l + (i / (d.ten.length - 1)) * (W - l - rr),
      Y = (v) => t + ((hi - v) / (hi - lo)) * (H - t - b),
      n = d.L.length,
      z = d.L.at(-1),
      a = d.L[0],
      P1 = (q) => q.p.map((v, i) => [X(i), Y(v)]);
    let s = '';
    if (!m) {
      for (let sv = nice((hi - lo) / 6), v = Math.ceil(lo / sv) * sv; v <= hi; v += sv)
        s += `<path d="M${l} ${f1(Y(v))}H${W - rr}" stroke="${P.grid}"/>` + T(l - 8, Y(v) + 4, +v.toFixed(2) + '%', { c: P.mut, a: 'end' });
      let end = -1e9;
      d.ten.forEach((q, i) => {
        const w = width(q, 11),
          x = i ? X(i) - w / 2 : X(0);
        if (x < end + 6) return;
        end = x + w;
        s += T(X(i), H - 8, q, { c: P.ink2, a: i ? 'middle' : 'start' });
      });
    }
    s += `<path d="${mono(P1(z))}${mono(P1(a).reverse()).replace('M', 'L')}Z" fill="${P.s[0]}" opacity=".11"/>`;
    d.L.forEach((q, j) => {
      const f = j / (n - 1),
        on = j === n - 1;
      s += `<path d="${mono(P1(q))}" fill="none" stroke="${on ? P.s[0] : mix(P.soft, P.s[0], f * 0.75)}" stroke-width="${on ? (m ? 2.6 : 4) : m ? 0.9 : 1.4}" stroke-linecap="round"/>`;
    });
    P1(z).forEach(
      (p, i) =>
        (s += `<circle cx="${f1(p[0])}" cy="${f1(p[1])}" r="${m ? 1.8 : 4.5}" fill="${P.s[0]}" stroke="${P.bg}" stroke-width="${m ? 0.8 : 2}"${tip(`${d.ten[i]} · ${pc(z.p[i])} · ${sg(d.df[i]).replace(/\.\d$/, '')} `.replace(/ · [^·]*$/, ` · ${d.df[i] > 0 ? '+' : '−'}${Math.abs(d.df[i]).toFixed(2)} points`))}/>`),
    );
    if (!m) {
      const g = Y(z.p.at(-1)),
        h = Y(a.p.at(-1)),
        q = Math.abs(g - h) < 15 ? 15 : 0;
      s +=
        T(W - rr + 10, g + 4 + (g > h ? q / 2 : -q / 2), d.dt(z.k), { c: P.ink, w: 700, s: 12 }) + T(W - rr + 10, h + 4 - (g > h ? q / 2 : -q / 2), d.dt(a.k), { c: P.mut, s: 12 });
      const i = d.i,
        x = X(i),
        ya = Y(a.p[i]),
        yz = Y(z.p[i]),
        lab = `${d.df[i] > 0 ? '+' : '−'}${Math.abs(d.df[i]).toFixed(2)} points`;
      s +=
        `<path d="M${f1(x)} ${f1(ya)}V${f1(yz + 6)}" stroke="${P.ink}" stroke-width="1.4"/><circle cx="${f1(x)}" cy="${f1(ya)}" r="3" fill="${P.ink}"/>` +
        T(x + 9, (ya + yz) / 2 + 5, lab, { c: P.ink, w: 700, s: 13, halo: P.bg });
    }
    return s;
  },
};

/* Income bridge */
D.bridge = {
  calc(rows, r) {
    let c = 0;
    const n = rows.length;
    if (n < 3) fail('A bridge needs a start, at least one step and an end.');
    if (n > 16) fail(`"${N[r.n]}" has ${n} steps, too many to read. Pick one with 16 or fewer.`);
    const should = sum(rows.slice(0, -1), r.v),
      ends = rows.at(-1)[r.v];
    if (Math.abs(should - ends) > Math.max(1e-6, Math.abs(ends) * 0.005))
      fail(
        `The bridge does not add up: “${rows[0][r.n]}” and the steps come to ${cr(should)}, but “${rows.at(-1)[r.n]}” says ${cr(ends)}. The first row must be the start and the last row the end.`,
      );
    const q = rows.map((x, i) => {
        const tot = i === 0 || i === n - 1,
          a = tot ? 0 : c,
          b = tot ? x[r.v] : c + x[r.v];
        c = b;
        return { k: x[r.n], v: x[r.v], a, b, tot };
      }),
      dl = q.at(-1).v - q[0].v,
      mv = q.filter((x) => !x.tot),
      dn = mv.reduce((m, x) => (x.v < m.v ? x : m));
    return {
      q,
      say: `${dl < 0 ? 'Down' : 'Up'} ${cr(Math.abs(dl))}${dn.v < 0 ? `${dl > 0 ? ', even after' : '. The biggest drop is'} “${dn.k}”${dl > 0 ? ' took' : ','} ${cr(Math.abs(dn.v))}` : ''}`,
      sub: `From “${q[0].k}” to “${q.at(-1).k}”, one step per ${low(N[r.n])}.`,
    };
  },
  draw(d, W, H, P, m) {
    const l = m ? 4 : 8,
      t = m ? 10 : 26,
      b = m ? 6 : 42,
      q = d.q,
      n = q.length,
      st = q.filter((x) => !x.tot),
      lo0 = Math.min(...q.flatMap((x) => (x.tot ? [x.b] : [x.a, x.b]))),
      hi = Math.max(...q.flatMap((x) => [x.a, x.b])),
      lo = lo0 < 0 ? lo0 * 1.05 : Math.max(0, lo0 - (hi - lo0) * 0.55),
      Y = (v) => t + ((hi - v) / (hi - lo)) * (H - t - b),
      w = (W - 2 * l) / n,
      g = w * 0.1;
    let s = '';
    q.forEach((x, i) => {
      const X = l + i * w + g,
        y1 = Y(Math.max(x.a, x.b)),
        y2 = x.tot ? H - b : Y(Math.min(x.a, x.b)),
        c = x.tot ? P.s[0] : x.v > 0 ? P.s[1] : P.bad,
        W2 = w - 2 * g;
      s += `<rect x="${f1(X)}" y="${f1(y1)}" width="${f1(W2)}" height="${f1(Math.max(2, y2 - y1))}" rx="${m ? 2 : 5}" fill="${c}"${tip(x.k + ' · ' + (x.tot ? cr(x.v) : sg(x.v) + unit()))}/>`;
      if (x.tot && !m && lo > 0)
        s += `<path d="M${f1(X - 2)} ${H - b - 18}l${f1(W2 / 4 + 1)} -7 ${f1(W2 / 4)} 7 ${f1(W2 / 4)} -7 ${f1(W2 / 4 + 3)} 7" fill="none" stroke="${P.bg}" stroke-width="4"/>`;
      if (i < n - 1) s += `<path d="M${f1(X + W2)} ${f1(Y(x.b))}h${f1(2 * g)}" stroke="${P.mut}" stroke-width="${m ? 1 : 1.5}"/>`;
      if (!m) {
        const ws = x.k.split(' ');
        let a = '',
          bb = '';
        ws.forEach((z) => {
          if (!bb && tw(a + ' ' + z, 11.5) < w - 4) a = (a + ' ' + z).trim();
          else bb = (bb + ' ' + z).trim();
        });
        s +=
          T(X + W2 / 2, y1 - 7, x.tot ? num(x.v) : sg(x.v), { c: P.ink, w: 700, s: x.tot ? 16 : 13, a: 'middle' }) +
          T(X + W2 / 2, H - b + 17, a, { c: P.ink2, a: 'middle', s: 11.5 }) +
          (bb ? T(X + W2 / 2, H - b + 31, cut(bb, w, 11.5), { c: P.ink2, a: 'middle', s: 11.5 }) : '');
      }
    });
    return s;
  },
};

/* Who holds our money */
D.packed = {
  calc(rows, r) {
    const q = [
        ...by(
          rows.filter((x) => !x._n),
          r.n,
        ),
      ]
        .map(([k, z]) => ({ k, v: sum(z, r.v) }))
        .sort((a, b) => b.v - a.v),
      tot = sum(rows, r.v),
      cnt = q.length + rows.reduce((s, x) => s + (x._n ?? 0), 0),
      n = Math.min(5, Math.ceil(q.length / 3)),
      sh = (q.slice(0, n).reduce((s, x) => s + x.v, 0) / tot) * 100;
    const pl = [];
    q.slice(0, 60).forEach((o) => {
      const r = Math.sqrt(o.v);
      let best = null;
      if (!pl.length) best = [0, 0];
      else if (pl.length === 1) best = [pl[0].x + pl[0].r + r + 0.25, 0];
      else
        for (let i = 0; i < pl.length; i++)
          for (let j = i + 1; j < pl.length; j++) {
            const a = pl[i],
              b = pl[j],
              R1 = a.r + r + 0.25,
              R2 = b.r + r + 0.25,
              dx = b.x - a.x,
              dy = b.y - a.y,
              D = Math.hypot(dx, dy);
            if (D > R1 + R2 || !D) continue;
            const p = (R1 * R1 - R2 * R2 + D * D) / (2 * D),
              h = Math.sqrt(Math.max(0, R1 * R1 - p * p));
            for (const s of [1, -1]) {
              const x = a.x + (p * dx - s * h * dy) / D,
                y = a.y + (p * dy + s * h * dx) / D,
                w = x * x * 0.34 + y * y;
              if (best && w >= best[2]) continue;
              if (pl.every((c) => (c.x - x) ** 2 + (c.y - y) ** 2 >= (c.r + r + 0.24) ** 2)) best = [x, y, w];
            }
          }
      pl.push({ ...o, r, x: best[0], y: best[1] });
    });
    return {
      pl,
      n,
      tot,
      sh,
      cnt,
      say: n > 1 ? `The ${n} biggest names hold ${sh.toFixed(0)}% of the total` : `${q[0].k} holds ${sh.toFixed(0)}% of the total`,
      sub: `One circle per ${low(N[r.n])}, sized by ${low(N[r.v])}${cnt > 60 ? `. The 60 biggest of ${commas(String(cnt))} are drawn` : ''}.`,
    };
  },
  draw(d, W, H, P, m) {
    const x0 = Math.min(...d.pl.map((c) => c.x - c.r)),
      x1 = Math.max(...d.pl.map((c) => c.x + c.r)),
      y0 = Math.min(...d.pl.map((c) => c.y - c.r)),
      y1 = Math.max(...d.pl.map((c) => c.y + c.r)),
      k = Math.min((W - 6) / (x1 - x0), (H - 6) / (y1 - y0)),
      ox = W / 2 - (k * (x0 + x1)) / 2,
      oy = H / 2 - (k * (y0 + y1)) / 2;
    let s = '';
    d.pl.forEach((c, i) => {
      const x = ox + k * c.x,
        y = oy + k * c.y,
        r = k * c.r,
        on = i < d.n;
      s += `<circle cx="${f1(x)}" cy="${f1(y)}" r="${f1(r)}" fill="${on ? P.s[0] : P.soft}"${tip(`${c.k} · ${cr(c.v)} · ${((c.v / d.tot) * 100).toFixed(1)}%`)}/>`;
      if (!m && r > 22) {
        const z = Math.max(10.5, Math.min(on ? 15 : 12, r / 3.6)),
          ws = c.k.split(' '),
          two = ws.length > 1 && tw(c.k, z) > r * 1.75,
          c1 = on ? P.on : P.ink;
        if (tw(two ? ws.reduce((a, b) => (a.length > b.length ? a : b)) : c.k, z) < r * 1.9)
          s +=
            (two
              ? T(x, y - z * 0.55, ws[0], { c: c1, a: 'middle', w: 600, s: z }) + T(x, y + z * 0.6, ws.slice(1).join(' '), { c: c1, a: 'middle', w: 600, s: z })
              : T(x, y - 1, c.k, { c: c1, a: 'middle', w: 600, s: z })) + T(x, y + (two ? z * 1.75 : z * 1.15), num(c.v), { c: on ? P.on : P.ink2, a: 'middle', s: z * 0.95 });
      }
    });
    return s;
  },
};

/* District spikes */
D.map = {
  calc(rows, r) {
    const q = [...by(rows, r.p)]
        .map(([k, z]) => ({ k, v: sum(z, r.v), g: BD_MAP.find((b) => b[0] === k) }))
        .filter((x) => x.v > 0)
        .sort((a, b) => b.v - a.v),
      tot = q.reduce((s, x) => s + x.v, 0),
      miss = q.filter((x) => !x.g);
    return {
      q,
      tot,
      miss,
      say: `${q[0].k} holds ${((q[0].v / tot) * 100).toFixed(0)}% of the total${q[1] ? `, ${q[1].k} ${((q[1].v / tot) * 100).toFixed(0)}%` : ''}`,
      sub: `The taller the spike, the more. ${many(q.length, 'district')} have some.${
        miss.length
          ? ' Not on the map: ' +
            miss
              .slice(0, 6)
              .map((x) => `${x.k} (${cr(x.v)})`)
              .join(', ') +
            (miss.length > 6 ? ` and ${miss.length - 6} more` : '') +
            '.'
          : ''
      }`,
    };
  },
  draw(d, W, H, P, m) {
    const wide = W / H > 1.15,
      mw = 720,
      mh = 985,
      mx = d.q[0].v,
      hh = H * 0.36,
      size = (top) => Math.min((wide ? W * 0.56 : W) / mw, (H - top - 4) / mh);
    // the map stands lower where a tall spike in the north needs the room
    let oy = m ? 14 : 34;
    for (let go = 0; go < 12; go++) oy = Math.max(oy, ...d.q.filter((q) => q.g).map((q) => (q.v / mx) * hh + 3 - q.g[3] * size(oy)));
    const k = size(oy),
      ox = (wide ? W * (m ? 0.5 : 0.3) : W / 2) - (k * mw) / 2,
      g = gid();
    let s = `<defs><linearGradient id="${g}" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="${P.s[0]}"/><stop offset="1" stop-color="${P.s[0]}" stop-opacity=".25"/></linearGradient></defs><g transform="translate(${f1(ox)} ${f1(oy)}) scale(${k.toFixed(4)})">`;
    const has = new Set(d.q.map((q) => q.k));
    BD_MAP.forEach((b) => (s += `<path d="${b[4]}" fill="${has.has(b[0]) ? P.soft : P.land}" stroke="${P.edge}" stroke-width="${f1((m ? 0.5 : 1) / k)}"/>`));
    s += '</g>';
    const pl = d.q
        .filter((q) => q.g)
        .map((q) => ({ ...q, x: ox + q.g[2] * k, y: oy + q.g[3] * k }))
        .sort((a, b) => a.y - b.y),
      w = m ? 3.2 : Math.max(6, W * 0.011);
    pl.forEach((q) => {
      const h = Math.max(4, Math.min((q.v / mx) * hh, 9e9)),
        y = q.y - h;
      s += `<path d="M${f1(q.x - w)} ${f1(q.y)}L${f1(q.x)} ${f1(y)}L${f1(q.x + w)} ${f1(q.y)}Z" fill="url(#${g})" stroke="${P.s[0]}" stroke-width="${m ? 0.9 : 1.6}" stroke-linejoin="round"${tip(`${q.k} · ${cr(q.v)} · ${((q.v / d.tot) * 100).toFixed(1)}%`)}/>`;
    });
    if (!m && wide) {
      const n = Math.min(9, d.q.length, Math.floor((H - 20) / 30)),
        x = W * 0.64,
        st = (H - 20) / n,
        bw = W - x - 8;
      d.q.slice(0, n).forEach((q, i) => {
        const y = 14 + i * st;
        s +=
          T(x, y + 6, q.k, { c: P.ink, w: 600, s: 12 }) +
          T(W - 8, y + 6, cr(q.v), { c: P.ink2, a: 'end', s: 12 }) +
          `<rect x="${f1(x)}" y="${f1(y + 12)}" width="${f1(bw)}" height="5" rx="2.5" fill="${P.land}"/><rect x="${f1(x)}" y="${f1(y + 12)}" width="${f1((bw * q.v) / mx)}" height="5" rx="2.5" fill="${P.s[0]}"/>`;
      });
    }
    return s;
  },
};

/* Money ribbons */
D.flow = {
  calc(rows, r) {
    rows = fold(fold(rows, r.a, r.v, 8), r.b, r.v, 8);
    const S = (k) => [...by(rows, k)].map(([n, z]) => ({ n, v: sum(z, r.v) })).sort((a, b) => b.v - a.v),
      A = S(r.a),
      B = S(r.b),
      tot = A.reduce((s, x) => s + x.v, 0),
      L = [];
    A.forEach((a, i) =>
      B.forEach((b, j) => {
        const v = sum(
          rows.filter((x) => x[r.a] === a.n && x[r.b] === b.n),
          r.v,
        );
        if (v) L.push({ i, j, v });
      }),
    );
    const w = L.reduce((m, x) => (x.v > m.v ? x : m));
    return {
      A,
      B,
      L,
      tot,
      w,
      say: `The biggest stream is ${A[w.i].n} into ${B[w.j].n}: ${cr(w.v)}`,
      sub: `${N[r.a]} on the left, ${low(N[r.b])} on the right. A ribbon is as thick as what it carries.`,
    };
  },
  draw(d, W, H, P, m) {
    const l = m ? 4 : 116,
      rr = m ? 4 : 128,
      t = m ? 6 : 8,
      bw = m ? 6 : 13,
      g = m ? 4 : 11,
      col = (i) => P.s[i % 8],
      X2 = W - rr - bw;
    let s = '<defs>';
    const lay = (N) => {
        const k = (H - 2 * t - g * (N.length - 1)) / N.reduce((q, x) => q + x.v, 0);
        let y = t;
        return N.map((x) => {
          const o = { ...x, y, h: x.v * k, k, c: y };
          y += o.h + g;
          return o;
        });
      },
      A = lay(d.A),
      B = lay(d.B);
    let q = '';
    d.L.forEach((e) => {
      const a = A[e.i],
        b = B[e.j],
        h1 = e.v * a.k,
        h2 = e.v * b.k,
        y1 = a.c,
        y2 = b.c,
        id = gid(),
        xm = (l + bw + X2) / 2;
      a.c += h1;
      b.c += h2;
      s += `<linearGradient id="${id}"><stop offset="0" stop-color="${col(e.i)}" stop-opacity=".72"/><stop offset="1" stop-color="${col(e.i)}" stop-opacity=".26"/></linearGradient>`;
      q += `<path d="M${l + bw} ${f1(y1)}C${f1(xm)} ${f1(y1)} ${f1(xm)} ${f1(y2)} ${X2} ${f1(y2)}V${f1(y2 + h2)}C${f1(xm)} ${f1(y2 + h2)} ${f1(xm)} ${f1(y1 + h1)} ${l + bw} ${f1(y1 + h1)}Z" fill="url(#${id})"${tip(`${a.n} to ${b.n} · ${cr(e.v)}`)}/>`;
    });
    s += '</defs>' + q;
    A.forEach((a, i) => {
      s += `<rect x="${l}" y="${f1(a.y)}" width="${bw}" height="${f1(a.h)}" rx="3" fill="${col(i)}"/>`;
      if (!m) s += T(l - 10, a.y + a.h / 2 - 1, cut(a.n, l - 12, 12), { c: P.ink, w: 600, a: 'end', s: 12 }) + T(l - 10, a.y + a.h / 2 + 13, cr(a.v), { c: P.mut, a: 'end' });
    });
    B.forEach((b) => {
      s += `<rect x="${X2}" y="${f1(b.y)}" width="${bw}" height="${f1(b.h)}" rx="3" fill="${P.ink2}"/>`;
      if (!m)
        s +=
          T(X2 + bw + 10, b.y + b.h / 2 - 1, cut(b.n, rr - 12, 12), { c: P.ink, w: 600, s: 12 }) +
          T(X2 + bw + 10, b.y + b.h / 2 + 13, `${cr(b.v)} · ${((b.v / d.tot) * 100).toFixed(0)}%`, { c: P.mut });
    });
    return s;
  },
};

/* Branch ledger */
D.ledger = {
  calc(rows, r) {
    const ds = [...new Set(rows.map((x) => x[r.d]))].sort();
    twoDates(ds);
    const q = [...by(rows, r.n)]
        .map(([k, z]) => {
          const p = ds.map((d) =>
            sum(
              z.filter((x) => x[r.d] === d),
              r.v,
            ),
          );
          return {
            k,
            p,
            v: p.at(-1),
            g: grew(p[0], p.at(-1)),
            r: wavg(
              z.filter((x) => x[r.d] === ds.at(-1)),
              r.r,
              r.v,
            ),
          };
        })
        .sort((a, b) => b.v - a.v),
      old = q.filter((x) => x.g != null);
    if (!old.length) fail(`No ${low(N[r.n])} has ${low(N[r.v])} on the first date, so nothing can be compared.`);
    const up = old.reduce((m, x) => (x.g > m.g ? x : m)),
      dn = old.reduce((m, x) => (x.g < m.g ? x : m)),
      tot = q.reduce((s, x) => s + x.v, 0);
    return {
      q,
      up,
      dn,
      ds,
      tot,
      r0: Math.min(...q.map((x) => x.r)),
      r1: Math.max(...q.map((x) => x.r)),
      say: `${up.k} ${up.g < 0 ? 'shrank' : 'grew'} ${Math.abs(up.g).toFixed(0)}% ${span(ds[0], ds.at(-1))}${dn.g < 0 && dn !== up ? `, while ${dn.k} shrank ${Math.abs(dn.g).toFixed(0)}%` : ''}`,
      sub: `${ds.length} dates, ${low(N[r.v])} at ${dm(ds.at(-1))} ${ds.at(-1).slice(0, 4)}, the change since ${my(ds[0])} and ${low(N[r.r])}.`,
    };
  },
  draw(d, W, H, P, m) {
    const hd = m ? 0 : 24,
      rowh = Math.min(38, (H - hd) / Math.min(d.q.length, m ? 7 : Math.max(4, Math.floor((H - hd) / 25)))),
      n0 = Math.min(d.q.length, Math.floor((H - hd + 1) / rowh)),
      n = !m && n0 < d.q.length ? n0 - 1 : n0,
      c = m ? [0, 0.34, 0.7] : [0.17, 0.43, 0.72, 0.86],
      mx = d.q[0].v;
    let s = '';
    if (!m)
      ([
        [N.n, 0],
        [my(d.ds[0]) + ' on', c[0]],
        [N.v + (U ? ', ' + U : ''), c[1]],
        ['Change', c[2]],
        [N.r, c[3]],
      ].forEach(([t, x], i) => (s += T(x * W, 12, cut(t, ((c[i] ?? 1) - x) * W - 8), { c: P.mut }))),
        (s += `<path d="M0 20H${W}" stroke="${P.grid}"/>`));
    d.q.slice(0, n).forEach((q, i) => {
      const y = hd + i * rowh,
        my2 = y + rowh / 2,
        on = q === d.up || q === d.dn,
        c1 = q === d.dn && q.g < 0 ? P.bad : P.s[0],
        lo = Math.min(...q.p),
        hi = Math.max(...q.p),
        sx = c[0] * W,
        sw = (c[1] - c[0]) * W - (m ? 8 : 26),
        pts = q.p.map((v, j) => [sx + 3 + (j / (q.p.length - 1)) * sw, y + rowh * 0.8 - ((v - lo) / (hi - lo || 1)) * rowh * 0.6]);
      if (i) s += `<path d="M0 ${f1(y)}H${W}" stroke="${P.grid}"/>`;
      if (!m) s += T(0, my2 + 4, cut(q.k, c[0] * W - 6, 12), { c: P.ink, w: on ? 700 : 500, s: 12.5 });
      s += `<path d="${line(pts)}L${f1(pts.at(-1)[0])} ${f1(y + rowh * 0.86)}L${f1(pts[0][0])} ${f1(y + rowh * 0.86)}Z" fill="${on ? c1 : P.mut}" opacity=".15"/><path d="${line(pts)}" fill="none" stroke="${on ? c1 : P.mut}" stroke-width="${m ? 1.4 : 2}" stroke-linejoin="round"/><circle cx="${f1(pts.at(-1)[0])}" cy="${f1(pts.at(-1)[1])}" r="${m ? 1.7 : 3}" fill="${on ? c1 : P.mut}"/>`;
      const bx = c[1] * W,
        bw = ((m ? 1 : c[2]) - c[1]) * W - (m ? 6 : 66),
        bh = Math.min(12, rowh * 0.4);
      s += `<rect x="${f1(bx)}" y="${f1(my2 - bh / 2)}" width="${f1(Math.max(2, (bw * q.v) / mx))}" height="${f1(bh)}" rx="${m ? 1.5 : 3}" fill="${on ? c1 : P.soft}"${tip(q.k + ' · ' + cr(q.v))}/>`;
      if (!m) {
        const rx = c[3] * W,
          rw = W - rx - 50,
          X = rx + 5 + ((q.r - d.r0) / (d.r1 - d.r0 || 1)) * rw;
        s +=
          T(bx + (bw * q.v) / mx + 7, my2 + 4, num(q.v), { c: P.ink, s: 12, w: 600 }) +
          T(c[2] * W, my2 + 4, q.g == null ? 'new' : (q.g < 0 ? '▼ ' : '▲ ') + Math.abs(q.g).toFixed(1) + '%', { c: on ? c1 : P.ink2, w: on ? 700 : 400, s: 12 }) +
          `<path d="M${f1(rx + 5)} ${f1(my2)}h${f1(rw)}" stroke="${P.grid}" stroke-width="3" stroke-linecap="round"/><circle cx="${f1(X)}" cy="${f1(my2)}" r="4.5" fill="${P.ink2}"/>` +
          T(W, my2 + 4, pc(q.r), { c: P.ink2, a: 'end', s: 12 });
      }
    });
    if (!m && n < d.q.length) s += T(0, hd + n * rowh + 15, `and ${d.q.length - n} more, ${cr(sum(d.q.slice(n), 'v'))}`, { c: P.mut, s: 12 });
    return s;
  },
};

/* Branch race */
D.race = {
  calc(rows, r) {
    const ds = [...new Set(rows.map((x) => x[r.d]))].sort();
    twoDates(ds);
    let g = [...by(rows, r.n)].map(([k, z]) => ({
      k,
      p: ds.map((d) =>
        sum(
          z.filter((x) => x[r.d] === d),
          r.v,
        ),
      ),
    }));
    const all = g.length;
    if (all < 2) fail(`"${N[r.n]}" has one value only, so there is no race.`);
    g.forEach((q) => (q.r = ds.map((_, i) => 1 + g.filter((o) => o.p[i] > q.p[i]).length)));
    g.sort((a, b) => a.r.at(-1) - b.r.at(-1));
    g = g.slice(0, 20);
    const mv = (q) => q.r[0] - q.r.at(-1),
      up = g.reduce((m, x) => (mv(x) > mv(m) ? x : m)),
      dn = g.reduce((m, x) => (mv(x) < mv(m) ? x : m)),
      pl = (n) => n + (n === 1 ? ' place' : ' places');
    return {
      g,
      ds,
      up,
      dn,
      say: [mv(up) > 0 && `${up.k} climbed ${pl(mv(up))}`, mv(dn) < 0 && `${dn.k} fell ${pl(-mv(dn))}`].filter(Boolean).join(', ') || 'No one changed places',
      sub: `Rank by ${low(N[r.v])}, ${my(ds[0])} to ${my(ds.at(-1))}.${all > 20 ? ` The first 20 of ${all} are drawn.` : ''}`,
      worst: Math.max(...g.flatMap((q) => q.r)),
    };
  },
  draw(d, W, H, P, m) {
    const l = m ? 8 : 118,
      rr = m ? 8 : 118,
      t = m ? 8 : 12,
      b = m ? 8 : 28,
      n = d.worst,
      X = (i) => l + (i / (d.ds.length - 1)) * (W - l - rr),
      Y = (r) => t + ((r - 1) / Math.max(1, n - 1)) * (H - t - b);
    let s = '';
    const O = [...d.g].sort((a, z) => (a === d.up || a === d.dn) - (z === d.up || z === d.dn));
    O.forEach((q) => {
      const on = q === d.up || q === d.dn,
        c = q === d.up ? P.s[0] : q === d.dn ? P.bad : P.soft,
        pts = q.r.map((r, i) => [X(i), Y(r)]),
        f = q.r[0],
        z = q.r.at(-1);
      s += `<path d="${smooth(pts)}" fill="none" stroke="${P.bg}" stroke-width="${m ? 5 : on ? 11 : 7}"/><path d="${smooth(pts)}" fill="none" stroke="${c}" stroke-width="${m ? (on ? 3.2 : 1.8) : on ? 7 : 3.5}" stroke-linecap="round"${tip(`${q.k} · ${f} → ${z} · ${cr(q.p.at(-1))}`)}/>`;
      if (!m)
        s +=
          `<circle cx="${f1(X(0))}" cy="${f1(Y(f))}" r="${on ? 6 : 4}" fill="${c}"/><circle cx="${f1(X(d.ds.length - 1))}" cy="${f1(Y(z))}" r="${on ? 10 : 4}" fill="${c}"/>` +
          (on ? T(X(d.ds.length - 1), Y(z) + 4, z, { c: P.bg, a: 'middle', w: 800, s: 11 }) : '') +
          T(l - 14, Y(f) + 4, `${cut(q.k, l - 34, 12)}  ${f}`, { c: on ? P.ink : P.mut, a: 'end', w: on ? 700 : 400, s: 12 }) +
          T(W - rr + (on ? 16 : 14), Y(z) + 4, on ? cut(q.k, rr - 18, 12) : `${z}  ${cut(q.k, rr - 34, 12)}`, { c: on ? P.ink : P.mut, w: on ? 700 : 400, s: 12 });
    });
    const ev = Math.ceil(d.ds.length / 5);
    if (!m)
      d.ds.forEach((q, i) => {
        if (i % ev === 0) s += T(X(i), H - 7, my(q), { c: P.mut, a: 'middle' });
      });
    return s;
  },
};

/* Limits on one line */
D.limits = {
  calc(rows, r) {
    const low1 = (x) => /least|min|floor|above|over|more|≥|>/i.test(x),
      rule = (x) =>
        low1(x)
          ? 'at least'
          : /most|max|cap|ceiling|below|under|less|≤|</i.test(x)
            ? 'at most'
            : fail(`"${N[r.u]}" says “${x}”. It must say whether a limit is “at least” or “at most”.`);
    rows = rows.map((x) => ({ ...x, [r.u]: rule(x[r.u]) }));
    const nil = rows.find((x) => !x[r.l]);
    if (nil) fail(`The limit of “${nil[r.n]}” is zero or blank, so the room left can't be worked out.`);
    const h = (v, x) => ((x[r.u] === 'at least' ? v - x[r.l] : x[r.l] - v) / x[r.l]) * 100,
      q = rows.map((x) => ({ k: x[r.n], v: x[r.v], l: x[r.l], u: x[r.u], h: h(x[r.v], x), p: h(x[r.p], x) })).sort((a, b) => a.h - b.h),
      bad = q.filter((x) => x.h < 0);
    return {
      q,
      bad,
      say: bad.length ? `${q.length - bad.length} of ${q.length} limits are met. Furthest off: ${bad[0].k}` : `All ${q.length} limits are met. ${q[0].k} is the tightest`,
      sub: 'Every limit sits on the same line, so distance from it is the room left. The hollow ring is “' + N[r.p] + '”.',
    };
  },
  draw(d, W, H, P, m) {
    const l = m ? 6 : 158,
      rr = m ? 8 : 104,
      t = m ? 4 : 24,
      n = d.q.length,
      st = (H - t - (m ? 4 : 6)) / n,
      a = d.q.flatMap((x) => [x.h, x.p]),
      lo = Math.min(-8, ...a) * 1.25,
      hi = Math.max(2, ...a) * 1.05,
      X = (v) => l + ((v - lo) / (hi - lo)) * (W - l - rr),
      z = X(0);
    let s = `<rect x="${l}" y="${t}" width="${f1(z - l)}" height="${f1(H - t)}" fill="${P.bad}" opacity=".1"/>`;
    if (!m) s += T(z - 8, 14, 'Limit broken', { c: P.bad, a: 'end', w: 600 }) + T(z + 8, 14, 'Room left, % of the limit', { c: P.mut });
    d.q.forEach((q, i) => {
      const y = t + st * (i + 0.5),
        c = q.h < 0 ? P.bad : q.h < 5 ? P.hi : P.s[0],
        x = X(q.h);
      if (!m && i) s += `<path d="M0 ${f1(t + st * i)}H${W}" stroke="${P.grid}"/>`;
      s += `<path d="M${f1(z)} ${f1(y)}H${f1(x)}" stroke="${c}" stroke-width="${m ? 4 : 9}" stroke-linecap="round" opacity=".32"/><circle cx="${f1(X(q.p))}" cy="${f1(y)}" r="${m ? 2.6 : 5.5}" fill="${P.bg}" stroke="${P.mut}" stroke-width="${m ? 1 : 1.8}"${tip(`${q.k}, ${low(N.p)}: ${q.p.toFixed(1)}% room`)}/><circle cx="${f1(x)}" cy="${f1(y)}" r="${m ? 3.8 : 8.5}" fill="${c}" stroke="${P.bg}" stroke-width="${m ? 1 : 2}"${tip(`${q.k}: ${fig(q.v, 'v')} against ${q.u} ${fig(q.l, 'l')}`)}/>`;
      if (!m)
        s +=
          T(0, y + 4, cut(q.k, l, 12), { c: P.ink, w: 600, s: 12.5 }) +
          (st < 25
            ? T(W, y + 5, fig(q.v, 'v'), { c: q.h < 0 ? P.bad : P.ink, w: 700, s: 14, a: 'end' })
            : T(W, y - 1, fig(q.v, 'v'), { c: q.h < 0 ? P.bad : P.ink, w: 700, s: 14, a: 'end' }) +
              T(W, y + 12, `${q.u} ${fig(q.l, 'l')}`, { c: P.mut, a: 'end', s: 10.5 }));
    });
    return s + `<path d="M${f1(z)} ${t}V${H}" stroke="${P.ink}" stroke-width="${m ? 1.6 : 2.4}"/>`;
  },
};

/* Deposit river */
D.river = {
  calc(rows, r) {
    const ds = [...new Set(rows.map((x) => x[r.d]))].sort();
    twoDates(ds);
    let G = [...by(rows, r.g)].map(([k, z]) => ({
      k,
      p: ds.map((d) =>
        sum(
          z.filter((x) => x[r.d] === d),
          r.v,
        ),
      ),
    }));
    const all = ds.map((_, i) => G.reduce((s, g) => s + g.p[i], 0));
    if (all.some((v) => !(v > 0))) fail(`"${N[r.v]}" adds up to nothing on one of the dates, so there are no shares to show.`);
    G.sort((a, b) => b.p.at(-1) - a.p.at(-1));
    if (G.length > 7) {
      const o = G.slice(6);
      G = [...G.slice(0, 6), { k: 'Other', p: ds.map((_, i) => o.reduce((s, g) => s + g.p[i], 0)) }];
    }
    const n = all.length - 1;
    G.forEach((g) => {
      g.a = (g.p[0] / all[0]) * 100;
      g.z = (g.p[n] / all[n]) * 100;
    });
    const w = G.reduce((m, g) => (Math.abs(g.z - g.a) > Math.abs(m.z - m.a) ? g : m));
    return { ds, G, all, w, say: `${w.k} went from ${w.a.toFixed(0)}% to ${w.z.toFixed(0)}% of the total`, sub: `The width is ${low(N[r.v])}, ${my(ds[0])} to ${my(ds.at(-1))}.` };
  },
  draw(d, W, H, P, m) {
    const b = m ? 4 : 26,
      rr = m ? 4 : 128,
      l = 4,
      n = d.ds.length,
      mx = Math.max(...d.all),
      k = (H - b - 14) / mx,
      X = (i) => l + (i / (n - 1)) * (W - l - rr),
      ord = [],
      lab = [];
    d.G.forEach((g, i) => (i % 2 ? ord.push(g) : ord.unshift(g)));
    const y = d.all.map((v) => (H - b) / 2 - (v * k) / 2);
    let s = '';
    ord.forEach((g) => {
      const i = d.G.indexOf(g),
        top = g.p.map((v, j) => [X(j), y[j]]),
        bot = g.p.map((v, j) => [X(j), (y[j] += v * k)]);
      s += `<path d="${mono(top)}${mono([...bot].reverse()).replace('M', 'L')}Z" fill="${P.s[i]}" fill-opacity=".88" stroke="${P.bg}" stroke-width="${m ? 0.8 : 2}"${tip(`${g.k} · ${cr(g.p[0])} then, ${cr(g.p.at(-1))} now`)}/>`;
      lab.push([(top.at(-1)[1] + bot.at(-1)[1]) / 2, g]);
    });
    if (!m) {
      const two = (H - b) / lab.length > 29,
        gap = two ? 28 : 15;
      for (let i = 1; i < lab.length; i++) lab[i][0] = Math.max(lab[i][0], lab[i - 1][0] + gap);
      for (let i = lab.length - 1, lim = H - b - (two ? 10 : 0); i >= 0; i--) {
        lab[i][0] = Math.min(lab[i][0], lim);
        lim = lab[i][0] - gap;
      }
      lab.forEach(([y, g]) => {
        const w = g === d.w ? 700 : 600;
        s += two
          ? T(W - rr + 10, y, cut(g.k, rr - 12, 12), { c: P.ink, w, s: 12 }) + T(W - rr + 10, y + 13, `${g.z.toFixed(0)}%, was ${g.a.toFixed(0)}%`, { c: P.mut })
          : T(W - rr + 10, y + 4, `${cut(g.k, 90)} ${g.z.toFixed(0)}%`, { c: P.ink, w, s: 11 });
      });
    }
    const ev = Math.max(1, Math.round((d.ds.length - 1) / 4));
    if (!m)
      d.ds.forEach((q, i) => {
        if (i % ev === 0)
          s += `<path d="M${f1(X(i))} 0V${H - b + 4}" stroke="${P.bg}" opacity=".45"/>` + T(X(i), H - 7, my(q), { c: P.mut, a: i ? (i === n - 1 ? 'end' : 'middle') : 'start' });
      });
    return s;
  },
};

/* Balance sheet towers */
D.blocks = {
  calc(rows, r) {
    const sides = sidesOf(rows, r.side).reverse(),
      S = sides.map((k) => {
        const z = fold(
          rows.filter((x) => x[r.side] === k),
          r.n,
          r.v,
          12,
        );
        const it = [...by(z, r.n)].map(([n, q]) => ({ n, v: sum(q, r.v) })).sort((a, b) => b.v - a.v);
        return { k, it, t: it.reduce((s, x) => s + x.v, 0) };
      }),
      p = (i) => `${S[i].it[0].n}: ${((S[i].it[0].v / S[i].t) * 100).toFixed(0)}% of ${lowv(S[i].k)}`;
    return { S, say: `${p(0)}. ${p(1)}`, sub: `Both towers use one scale. ${S[0].k} ${cr(S[0].t)}, ${lowv(S[1].k)} ${cr(S[1].t)}.` };
  },
  draw(d, W, H, P, m) {
    const g = m ? 1.5 : 3,
      w = W * 0.24,
      mid = W * 0.012,
      t = m ? 4 : 22,
      mx = Math.max(...d.S.map((x) => x.t)),
      k = (H - t - g * 5) / mx;
    let s = '';
    d.S.forEach((S, i) => {
      const x = i ? W / 2 + mid : W / 2 - mid - w;
      let y = t;
      if (!m) s += T(i ? x : x + w, 12, `${S.k}  ${cr(S.t)}`, { c: P.ink, w: 700, s: 13, a: i ? 'start' : 'end' });
      S.it.forEach((o, j) => {
        const h = Math.max(1.5, o.v * k),
          c = mix(P.s[i], P.bg, Math.min(0.72, j * 0.15));
        s += `<rect x="${f1(x)}" y="${f1(y)}" width="${f1(w)}" height="${f1(h)}" rx="${m ? 2 : 5}" fill="${c}"${tip(`${o.n} · ${cr(o.v)} · ${((o.v / S.t) * 100).toFixed(1)}%`)}/>`;
        if (!m) {
          const Y = y + h / 2 + 4,
            pcx = ((o.v / S.t) * 100).toFixed(0) + '%';
          if (h > 13) s += T(i ? x + w + 12 : x - 12, Y, cut(o.n, W / 2 - w - 24, 12), { c: P.ink, w: 600, s: 12, a: i ? 'start' : 'end' });
          if (h > 20) s += T(x + w / 2, Y + (h > 90 ? 5 : 0), h > 90 ? pcx : `${num(o.v)} · ${pcx}`, { c: j < 3 ? P.bg : P.ink, w: 700, s: h > 90 ? 30 : 12, a: 'middle' });
          if (h > 90) s += T(x + w / 2, Y + 24, cr(o.v), { c: P.bg, s: 12, a: 'middle' });
        }
        y += h + g;
      });
    });
    return s;
  },
};

/* Who lends to whom */
D.chord = {
  calc(rows, r) {
    const us = (x) => /^(our|us|we)\b/i.test(x),
      size = new Map();
    rows.forEach((x) => [x[r.a], x[r.b]].forEach((k) => size.set(k, (size.get(k) ?? 0) + x[r.v])));
    const big = [...size].sort((a, b) => b[1] - a[1]).map((x) => x[0]);
    if (big.length > 8) {
      const keep = new Set(big.slice(0, 7)),
        to = (k) => (keep.has(k) ? k : 'Others');
      rows = rows.map((x) => ({ ...x, [r.a]: to(x[r.a]), [r.b]: to(x[r.b]) }));
    }
    const own = sum(
        rows.filter((x) => x[r.a] === x[r.b]),
        r.v,
      ),
      K = [...new Set(rows.flatMap((x) => [x[r.a], x[r.b]]))].sort((a, b) => us(b) - us(a) || (a === 'Others') - (b === 'Others') || (a < b ? -1 : 1));
    if (K.length < 2) fail('There is only one name on both sides, so nobody gives to another.');
    rows = rows.filter((x) => x[r.a] !== x[r.b]);
    const F = K.map((a) =>
        K.map((b) =>
          sum(
            rows.filter((x) => x[r.a] === a && x[r.b] === b),
            r.v,
          ),
        ),
      ),
      out = F.map((q) => q.reduce((s, v) => s + v, 0)),
      inn = K.map((_, j) => F.reduce((s, q) => s + q[j], 0)),
      net = out.map((v, i) => v - inn[i]),
      w = net.indexOf(Math.max(...net)),
      z = net.indexOf(Math.min(...net));
    return {
      N: K,
      F,
      out,
      inn,
      net,
      w,
      z,
      say: `${K[w]} gives the most more than it takes: ${cr(net[w])}. ${K[z]} takes the most: ${cr(-net[z])}`,
      sub: `From ${low(N[r.a])} to ${low(N[r.b])}. A band is as thick at each end as what that side gives; its colour is the bigger giver.${own ? ` ${cr(own)} between ${big.length > 8 ? 'the others' : 'a name and itself'} is not drawn.` : ''}`,
    };
  },
  draw(d, W, H, P, m) {
    const R = Math.min(W, H) / 2 - (m ? 5 : 38),
      r = R * 0.92,
      cx = W / 2,
      cy = H / 2,
      n = d.N.length,
      g = 0.05,
      tot = d.out.reduce((s, v) => s + v, 0),
      k = (6.28319 - n * g) / tot,
      A = [];
    let a = -1.5708,
      s = '';
    const pt = (q, t) => f1(cx + q * Math.cos(t)) + ' ' + f1(cy + q * Math.sin(t));
    d.N.forEach((_, i) => {
      A[i] = { a, e: a + d.out[i] * k, s: [] };
      let t = a;
      for (let q = 1; q < n; q++) {
        const j = (i + n - q) % n,
          e = t + d.F[i][j] * k;
        A[i].s[j] = [t, e];
        t = e;
      }
      a = A[i].e + g;
    });
    const L = [];
    for (let i = 0; i < n; i++)
      for (let j = i + 1; j < n; j++) {
        if (d.F[i][j] + d.F[j][i] > 0) L.push([i, j]);
      }
    L.sort((x, y) => d.F[y[0]][y[1]] + d.F[y[1]][y[0]] - d.F[x[0]][x[1]] - d.F[x[1]][x[0]]);
    L.forEach(([i, j]) => {
      const p = A[i].s[j],
        q = A[j].s[i],
        c = d.F[i][j] >= d.F[j][i] ? i : j;
      s += `<path d="M${pt(r, p[0])}A${f1(r)} ${f1(r)} 0 0 1 ${pt(r, p[1])}Q${cx} ${cy} ${pt(r, q[0])}A${f1(r)} ${f1(r)} 0 0 1 ${pt(r, q[1])}Q${cx} ${cy} ${pt(r, p[0])}Z" fill="${P.s[c]}" fill-opacity=".62" stroke="${P.bg}" stroke-width="${m ? 0.5 : 1}"${tip(`${d.N[i]} to ${d.N[j]} ${cr(d.F[i][j])}, back ${cr(d.F[j][i])}`)}/>`;
    });
    A.forEach((q, i) => {
      const o = q.e - q.a > 3.14159 ? 1 : 0;
      s += `<path d="M${pt(r + 3, q.a)}A${f1(r + 3)} ${f1(r + 3)} 0 ${o} 1 ${pt(r + 3, q.e)}L${pt(R + 4, q.e)}A${f1(R + 4)} ${f1(R + 4)} 0 ${o} 0 ${pt(R + 4, q.a)}Z" fill="${P.s[i]}"${tip(`${d.N[i]} gives ${cr(d.out[i])}, takes ${cr(d.inn[i])}`)}/>`;
      if (!m) {
        const t = (q.a + q.e) / 2,
          c = Math.cos(t),
          an = c > 0.15 ? 'start' : c < -0.15 ? 'end' : 'middle',
          X = cx + (R + 13) * c,
          Y = cy + (R + 15) * Math.sin(t) + (Math.sin(t) < -0.6 ? -11 : 0);
        s += T(X, Y, d.N[i], { c: P.ink, w: 700, s: 12.5, a: an }) + (an === 'middle' ? '' : T(X, Y + 13, `net ${sg(d.net[i])}`, { c: d.net[i] < 0 ? P.bad : P.mut, a: an }));
      }
    });
    return s;
  },
};

/* Rate spiral */
D.spiral = {
  calc(rows, r) {
    const d = rateCalc(rows, r);
    return {
      ...d,
      say: `${N[r.v]} peaked at ${pc(d.hi[1])} in ${my(d.hi[0])} and was last ${pc(d.z[1])}`,
      sub: `One turn is one year, starting in the middle. A thicker, stronger band is a higher ${low(N[r.v])}.`,
    };
  },
  draw(d, W, H, P, m) {
    const Y0 = +d.q[0][0].slice(0, 4),
      yr = (s) => {
        const [y, mo, dd] = s.split('-').map(Number),
          a = new Date(y, 0, 1);
        return y - Y0 + (new Date(y, mo - 1, dd) - a) / 864e5 / 366;
      },
      N = Math.ceil(yr(d.z[0])),
      R = Math.min(W, H) / 2 - (m ? 5 : 24),
      r0 = R * 0.16,
      st = (R - r0) / (N + 1),
      cx = W / 2,
      cy = H / 2,
      P0 = (t, o) => {
        const a = t * 6.28319 - 1.5708,
          q = r0 + st * (t + o);
        return [cx + q * Math.cos(a), cy + q * Math.sin(a)];
      };
    let s = '';
    if (!m)
      MON.forEach((n, i) => {
        const a = (i / 12) * 6.28319 - 1.5708;
        s +=
          `<path d="M${f1(cx + r0 * Math.cos(a))} ${f1(cy + r0 * Math.sin(a))}L${f1(cx + R * Math.cos(a))} ${f1(cy + R * Math.sin(a))}" stroke="${P.grid}"/>` +
          T(cx + (R + 11) * Math.cos(a), cy + (R + 11) * Math.sin(a) + 4, n, { c: P.ink2, w: 600, s: 11.5, a: 'middle' });
      });
    d.q.forEach((q, i) => {
      const t = yr(q[0]),
        t2 = i < d.q.length - 1 ? yr(d.q[i + 1][0]) : t + 0.019,
        f = (q[1] - d.lo[1]) / (d.hi[1] - d.lo[1] || 1),
        w = 0.12 + 0.78 * f,
        a = P0(t, 0.5 - w / 2),
        b = P0(t2 + 0.002, 0.5 - w / 2),
        c = P0(t2 + 0.002, 0.5 + w / 2),
        e = P0(t, 0.5 + w / 2);
      s += `<path d="${line([a, b, c, e])}Z" fill="${ramp(P.seq.slice(1), f)}"${tip(`${dateText(q[0], d.p)} · ${pc(q[1])}`)}/>`;
    });
    const h = P0(yr(d.hi[0]), 0.5);
    s += `<circle cx="${f1(h[0])}" cy="${f1(h[1])}" r="${m ? 3 : 6}" fill="${P.hi}" stroke="${P.bg}" stroke-width="${m ? 1 : 2}"/>`;
    if (!m) {
      for (let y = 0; y < N; y++) {
        const p = P0(y, 0.5);
        s += T(p[0] + 3, p[1] + 4, Y0 + y, { c: P.ink, w: 700, s: 10.5, halo: P.bg, a: 'middle' });
      }
      const right = h[0] > cx;
      s += T(right ? Math.min(W - 78, h[0] + 12) : h[0] - 12, h[1] + 4, 'Peak ' + pc(d.hi[1]), { c: P.ink, w: 700, s: 12.5, halo: P.bg, a: right ? 'start' : 'end' });
    }
    return s;
  },
};

/* Rate stripes */
D.stripes = {
  calc(rows, r) {
    const d = rateCalc(rows, r),
      n = d.q.filter((x) => x[1] > d.av).length;
    let c = 0;
    for (let i = d.q.length - 1; i >= 0 && d.q[i][1] > d.av; i--) c++;
    return {
      ...d,
      say: c > 3 ? `${N[r.v]} has stayed above its average for ${c} ${d.p}s in a row` : `${N[r.v]} was above its average in ${n} of ${d.q.length} ${d.p}s`,
      sub: `One stripe is one ${d.p}. Red is above the ${pc(d.av)} average, the other colour below.`,
    };
  },
  draw(d, W, H, P, m) {
    const b = m ? 0 : 46,
      n = d.q.length,
      w = W / n,
      mx = Math.max(d.hi[1] - d.av, d.av - d.lo[1]) || 1;
    let s = '',
      ly = '';
    d.q.forEach((q, i) => {
      const f = (q[1] - d.av) / mx;
      s += `<rect x="${f1(i * w)}" y="0" width="${(w + 0.4).toFixed(2)}" height="${H - b}" fill="${mix(P.land, f < 0 ? P.s[0] : P.bad, Math.pow(Math.abs(f), 0.7))}"${tip(`${dateText(q[0], d.p)} · ${pc(q[1])}`)}/>`;
      const y = q[0].slice(0, 4);
      if (!m && y !== ly) {
        ly = y;
        s += `<path d="M${f1(i * w)} ${H - b}v7" stroke="${P.mut}"/>` + T(i * w + 5, H - b + 17, y, { c: P.ink, w: 600, s: 12 });
      }
    });
    if (!m)
      [
        [d.lo, 'Lowest'],
        [d.hi, 'Highest'],
      ].forEach(([q, l]) => {
        const i = d.q.indexOf(q),
          x = Math.max(56, Math.min(W - 56, (i + 0.5) * w));
        s +=
          `<path d="M${f1((i + 0.5) * w)} ${H - b + 2}V${H - 17}" stroke="${P.ink}" stroke-width="1.4"/>` +
          T(x, H - 4, `${l} ${pc(q[1])}`, { c: P.ink, w: 700, s: 12, a: 'middle' });
      });
    return s;
  },
};

/* Branch flowers */
D.flowers = {
  calc(rows, r) {
    const off = rows.find((x) => !(x[r.v] >= 0 && x[r.v] <= 100));
    if (off) fail(`"${N[r.v]}" holds ${fig(off[r.v], '')}. A score must be from 0 to 100.`);
    const M = [...new Set(rows.map((x) => x[r.m]))],
      all = by(rows, r.n).size;
    if (M.length > 8) fail(`"${N[r.m]}" has ${M.length} measures, too many petals. Pick one with 8 or fewer.`);
    const G = [...by(rows, r.n)]
        .map(([k, z]) => {
          const p = M.map((m) => z.find((x) => x[r.m] === m)?.[r.v]),
            i = p.findIndex((v) => v == null);
          if (i >= 0) fail(`${k} has no score for ${M[i]}. Every ${low(N[r.n])} needs one for each measure.`);
          return { k, p, t: p.reduce((s, v) => s + v, 0) / M.length };
        })
        .sort((a, b) => b.t - a.t),
      z = G.at(-1),
      i = z.p.indexOf(Math.min(...z.p));
    return {
      M,
      G: G.slice(0, 18),
      say: `${G[0].k} blooms with ${G[0].t.toFixed(0)} of 100. ${z.k} is weakest, held back by ${lowv(M[i])}`,
      sub: `A longer petal is a higher score. The number in the middle is the average.${all > 18 ? ` The best 18 of ${all} are drawn.` : ''}`,
    };
  },
  draw(d, W, H, P, m) {
    const t = m ? 0 : 22,
      G = m ? d.G.slice(0, 6) : d.G,
      n = G.length;
    let best = [1, 0];
    for (let c = 1; c <= n; c++) {
      const q = Math.min(W / c, (H - t) / Math.ceil(n / c) - (m ? 0 : 14));
      if (q > best[1]) best = [c, q];
    }
    const c = best[0],
      rw = Math.ceil(n / c),
      cw = W / c,
      ch = (H - t) / rw,
      R = best[1] / 2 - 3,
      K = d.M.length;
    let s = m
      ? ''
      : key(
          0,
          13,
          d.M.map((x, i) => [P.s[i], x]),
          P,
        );
    G.forEach((g, i) => {
      const x = ((i % c) + 0.5) * cw,
        y = t + (Math.floor(i / c) + 0.5) * ch - (m ? 0 : 7),
        r0 = R * 0.2;
      s += `<circle cx="${f1(x)}" cy="${f1(y)}" r="${f1(R)}" fill="none" stroke="${P.grid}"/>`;
      g.p.forEach((v, j) => {
        const L = r0 + ((R - r0) * v) / 100,
          w = Math.min(L * 0.5, ((3.1416 * L * 0.62) / K) * 1.25);
        s += `<path d="M0 0C${f1(w)} ${f1(-L * 0.42)} ${f1(w)} ${f1(-L * 0.92)} 0 ${f1(-L)}C${f1(-w)} ${f1(-L * 0.92)} ${f1(-w)} ${f1(-L * 0.42)} 0 0Z" transform="translate(${f1(x)} ${f1(y)}) rotate(${f1((j * 360) / K)})" fill="${P.s[j]}" fill-opacity=".85"${tip(`${g.k} · ${d.M[j]} ${fig(v, '')} of 100`)}/>`;
      });
      s += `<circle cx="${f1(x)}" cy="${f1(y)}" r="${f1(R * 0.24)}" fill="${P.bg}"/>`;
      if (!m)
        s +=
          T(x, y + R * 0.1, g.t.toFixed(0), { c: P.ink, w: 800, s: Math.max(10, R * 0.26), a: 'middle' }) +
          T(x, y + R + 14, cut(g.k, cw - 6, 12), { c: P.ink, w: 600, s: 12, a: 'middle' });
    });
    return s;
  },
};

/* Stay or leave */
D.stay = {
  calc(rows, r) {
    const from = rows.reduce((m, x) => Math.min(m, x[r.t]), 1e9),
      un = (/day|week|month|quarter|year/i.exec(N[r.t])?.[0] ?? 'step').toLowerCase(),
      all = [...by(rows, r.c)]
        .map(([k, z]) => {
          const q = [...z].sort((a, b) => a[r.t] - b[r.t]),
            p = q.map((x, i) => (x[r.t] === from + i ? x[r.v] : fail(`${k} has no row for ${from + i} in "${N[r.t]}". Every step from the start is needed.`)));
          if (!(p[0] > 0)) fail(`${k} starts with nothing, so what is left can't be worked out.`);
          return { k, p };
        })
        .sort((a, b) => (a.k < b.k ? -1 : 1)),
      C = all.slice(-20),
      n = Math.max(...C.map((c) => c.p.length)),
      av = [...Array(n)].map((_, i) => {
        const q = C.filter((c) => c.p.length > i);
        return (q.reduce((s, c) => s + c.p[i], 0) / q.reduce((s, c) => s + c.p[0], 0)) * 100;
      }),
      i = Math.min({ quarter: 4, month: 12, week: 52, year: 1 }[un] ?? 4, n - 1),
      year = i === { quarter: 4, month: 12, week: 52, year: 1 }[un];
    return {
      C,
      n,
      av,
      i,
      un,
      say: `After ${year ? 'a year' : many(i, un)}, ${av[i].toFixed(0)}% is still here`,
      sub: `Each row is one value of “${N[r.c]}”. Read right to see how much is left.${all.length > 20 ? ` The last 20 of ${all.length} are drawn.` : ''}`,
    };
  },
  draw(d, W, H, P, m) {
    const l = m ? 2 : 116,
      t = m ? 2 : 24,
      rows = d.C.length + 1,
      g = m ? 1.5 : 3,
      w = (W - l) / d.n,
      h = (H - t) / rows,
      lo = Math.min(...d.C.flatMap((c) => c.p.map((v) => v / c.p[0]))) - 0.06;
    let s = '';
    if (!m) for (let i = 0; i < d.n; i++) s += T(l + (i + 0.5) * w, 13, i ? '+' + i : 'Start', { c: P.mut, a: 'middle' });
    d.C.forEach((c, j) => {
      if (!m) s += T(0, t + (j + 0.5) * h + 4, cut(c.k, l - 62, 12), { c: P.ink, w: 600, s: 12 }) + T(l - 12, t + (j + 0.5) * h + 4, cr(c.p[0]), { c: P.mut, a: 'end' });
      c.p.forEach((v, i) => {
        const f = v / c.p[0],
          q = (f - lo) / (1 - lo);
        s += `<rect x="${f1(l + i * w + g / 2)}" y="${f1(t + j * h + g / 2)}" width="${f1(w - g)}" height="${f1(h - g)}" rx="${m ? 1.5 : 5}" fill="${ramp(P.seq, q)}"${tip(`${c.k}, ${many(i, d.un)} later · ${cr(v)} left`)}/>`;
        if (!m && w > 30) s += T(l + (i + 0.5) * w, t + (j + 0.5) * h + 4, (f * 100).toFixed(0) + '%', { c: q > 0.55 ? P.bg : P.ink, a: 'middle', s: 12, w: 600 });
      });
    });
    if (!m) {
      const y = t + d.C.length * h;
      s += `<path d="M0 ${f1(y + 2)}H${W}" stroke="${P.ink}" stroke-width="1.4"/>` + T(0, y + h / 2 + 6, 'All together', { c: P.ink, w: 700, s: 12.5 });
      d.av.forEach((v, i) => (s += T(l + (i + 0.5) * w, y + h / 2 + 6, v.toFixed(0) + '%', { c: i === d.i ? P.bad : P.ink, w: 800, s: i === d.i ? 17 : 13, a: 'middle' })));
    }
    return s;
  },
};

/* Shock map */
D.shock = {
  calc(rows, r) {
    const X = [...new Set(rows.map((q) => q[r.x]))].sort((a, b) => a - b),
      Y = [...new Set(rows.map((q) => q[r.y]))].sort((a, b) => a - b);
    if (X.length > 60 || Y.length > 60) fail(`"${N[X.length > 60 ? r.x : r.y]}" has too many different values for a map. Pick one with 60 or fewer.`);
    const V = Y.map((y) => X.map((x) => rows.find((q) => q[r.x] === x && q[r.y] === y)?.[r.v] ?? null)),
      a = V.flat().filter((v) => v != null),
      n = a.filter((v) => v < 0).length,
      w = Math.min(...a),
      k = V.findIndex((q) => q.includes(w)),
      at = X[V[k].indexOf(w)],
      y0 = V[0],
      zi = X.findIndex((x, i) => x >= 0 && y0[i] < 0);
    return {
      X,
      Y,
      V,
      w,
      at,
      ay: Y[k],
      n,
      a,
      say: n ? `Below zero in ${n} of ${a.length} cases. The worst is ${cr(w)}` : `Never below zero. The lowest of ${a.length} cases is ${cr(w)}`,
      sub: `${N[r.v]} for each pair of ${low(N[r.x])} and ${low(N[r.y])}.${n ? ' On the white line it is zero.' : ''}${a.length < X.length * Y.length ? ' A gap has no number.' : ''}`,
    };
  },
  draw(d, W, H, P, m) {
    const l = m ? 2 : 46,
      t = m ? 2 : 6,
      b = m ? 2 : 44,
      nx = d.X.length,
      ny = d.Y.length,
      w = (W - l) / nx,
      h = (H - t - b) / ny,
      mx = Math.max(...d.a.map(Math.abs)) || 1,
      ex = Math.ceil(nx / 8),
      ey = Math.ceil(ny / 7),
      cx = (i) => l + (i + 0.5) * w,
      cy = (j) => H - b - (j + 0.5) * h;
    let s = '',
      nums = '';
    const z = [],
      zero = [];
    d.V.forEach((q, j) => {
      for (let i = 0; i < nx - 1; i++)
        if (q[i] != null && q[i + 1] != null && q[i] >= 0 !== q[i + 1] >= 0) {
          zero[j] = cx(i) + (w * q[i]) / (q[i] - q[i + 1]);
          z.push([zero[j], cy(j)]);
          break;
        }
    });
    d.V.forEach((q, j) =>
      q.forEach((v, i) => {
        if (v == null) return;
        s += `<rect x="${f1(l + i * w)}" y="${f1(H - b - (j + 1) * h)}" width="${f1(w + 0.5)}" height="${f1(h + 0.5)}" fill="${mix(P.land, v < 0 ? P.bad : P.s[1], Math.pow(Math.abs(v) / mx, 0.75))}"${tip(`${N.x} ${fig(d.X[i], 'x')} · ${N.y} ${fig(d.Y[j], 'y')} · ${sg(v)}${unit()}`)}/>`;
        // a number that the white line runs through is left to the pointer
        if (!m && i % 2 === 0 && j % 2 === 0 && w * 2 > 40 && h * 2 > 14 && !(zero[j] != null && Math.abs(zero[j] - cx(i)) < 20)) nums += T(cx(i), cy(j) + 4, sg(v), { c: P.ink, a: 'middle', s: 11, w: 500 });
      }),
    );
    if (z.length > 1) s += `<path d="${line(z)}" fill="none" stroke="#FFFFFF" stroke-width="${m ? 2.2 : 4}" stroke-linecap="round" stroke-linejoin="round"/>`;
    s += nums;
    const wx = cx(d.X.indexOf(d.at)),
      wy = cy(d.Y.indexOf(d.ay));
    s += `<rect x="${f1(wx - w / 2 + 1)}" y="${f1(wy - h / 2 + 1)}" width="${f1(w - 2)}" height="${f1(h - 2)}" fill="none" stroke="${P.ink}" stroke-width="${m ? 1.4 : 2.5}" rx="2"/>`;
    if (!m) {
      d.X.forEach((x, i) => {
        if (i % ex === 0) s += T(cx(i), H - b + 16, fig(x, 'x'), { c: P.ink2, a: 'middle' });
      });
      d.Y.forEach((y, j) => {
        if (j % ey === 0) s += T(l - 8, cy(j) + 4, fig(y, 'y'), { c: P.ink2, a: 'end' });
      });
      s +=
        T(l + (W - l) / 2, H - 6, N.x, { c: P.mut, a: 'middle', s: 11.5 }) +
        `<g transform="translate(11 ${f1(t + (H - t - b) / 2)}) rotate(-90)">${T(0, 0, N.y, { c: P.mut, a: 'middle', s: 11.5 })}</g>`;
    }
    return s;
  },
};

/* Loan moves */
D.moves = {
  calc(rows, r) {
    const K = grades([...new Set([...rows.map((x) => x[r.a]), ...rows.map((x) => x[r.b])])]);
    if (K.length > 12) fail(`There are ${K.length} classes, too many to read. Pick columns with 12 or fewer.`);
    const F = K.map((a) =>
      K.map((b) =>
        sum(
          rows.filter((x) => x[r.a] === a && x[r.b] === b),
          r.v,
        ),
      ),
    );
    let up = 0,
      dn = 0;
    F.forEach((q, i) =>
      q.forEach((v, j) => {
        if (j > i) dn += v;
        if (j < i) up += v;
      }),
    );
    return {
      N: K,
      F,
      up,
      dn,
      say: `${cr(dn)} got worse, ${cr(up)} got better`,
      sub: `From best to worst: ${K.join(', ')}. A row is ${low(N[r.a])}, a column ${low(N[r.b])}. Grey did not move.`,
    };
  },
  draw(d, W, H, P, m) {
    const l = m ? 4 : 112,
      t = m ? 4 : 30,
      n = d.N.length,
      w = (W - l - 4) / n,
      h = (H - t - 4) / n,
      q = Math.min(w, h) * 0.94,
      mv = d.F.flatMap((r, i) => r.filter((_, j) => i !== j)),
      mx = Math.max(...mv) || 1;
    let s = '';
    d.N.forEach((k, i) => {
      if (!m)
        s +=
          T(l - 14, t + (i + 0.5) * h + 4, cut(k, l - 16, 12), { c: P.ink, w: 600, s: 12, a: 'end' }) +
          T(l + (i + 0.5) * w, 14, cut(k, w - 6, 12), { c: P.ink, w: 600, s: 12, a: 'middle' });
      s += `<path d="M${l} ${f1(t + i * h)}H${W}M${f1(l + i * w)} ${t}V${H}" stroke="${P.grid}"/>`;
    });
    d.F.forEach((r, i) =>
      r.forEach((v, j) => {
        if (!v) return;
        const X = l + (j + 0.5) * w,
          Y = t + (i + 0.5) * h,
          z = Math.max(m ? 2 : 4, Math.min(1, Math.sqrt(v / mx)) * q),
          c = i === j ? P.soft : j > i ? P.bad : P.s[1];
        s += `<rect x="${f1(X - z / 2)}" y="${f1(Y - z / 2)}" width="${f1(z)}" height="${f1(z)}" rx="${m ? 1.5 : 5}" fill="${c}"${tip(`${d.N[i]} to ${d.N[j]} · ${cr(v)}`)}/>`;
        if (!m)
          s +=
            z > 30
              ? T(X, Y + 4, num(v).replace(/\.0$/, ''), { c: i === j ? P.ink : P.bg, w: 700, s: 13, a: 'middle' })
              : T(X + z / 2 + 5, Y + 4, num(v).replace(/\.0$/, ''), { c: P.ink2, s: 11.5 });
      }),
    );
    return s;
  },
};

/* Every 100 */
D.hundred = {
  calc(rows, r) {
    let q = [...by(rows, r.g)].map(([k, z]) => ({ k, v: sum(z, r.v) })).sort((a, b) => b.v - a.v);
    if (!(sum(q, 'v') > 0)) fail(`"${N[r.v]}" adds up to nothing here.`);
    if (q.length > 7) q = [...q.slice(0, 6), { k: 'Other', v: q.slice(6).reduce((s, x) => s + x.v, 0) }];
    const t = q.reduce((s, x) => s + x.v, 0);
    q.forEach((x) => {
      x.e = (x.v / t) * 100;
      x.n = Math.floor(x.e);
    });
    let left = 100 - q.reduce((s, x) => s + x.n, 0);
    [...q]
      .sort((a, b) => b.e - b.n - a.e + a.n)
      .slice(0, left)
      .forEach((x) => x.n++);
    return { q, t, say: `Of every 100, ${q[0].n} are in ${q[0].k}${q[1] ? ` and ${q[1].n} in ${q[1].k}` : ''}`, sub: `One square is 1% of ${cr(t)}.` };
  },
  draw(d, W, H, P, m) {
    const wide = W > H * 1.35,
      S = Math.min(H - 2, wide ? W * (m ? 0.62 : 0.56) : W),
      c = S / 10,
      ox = m || !wide ? (W - S) / 2 : 0;
    let s = '',
      i = 0;
    d.q.forEach((q, j) => {
      for (let n = 0; n < q.n; n++, i++)
        s += `<rect x="${f1(ox + Math.floor(i / 10) * c + c * 0.06)}" y="${f1((9 - (i % 10)) * c + c * 0.06 + (H - S) / 2)}" width="${f1(c * 0.88)}" height="${f1(c * 0.88)}" rx="${f1(c * 0.16)}" fill="${P.s[j]}"${tip(`${q.k} · ${cr(q.v)} · ${q.e.toFixed(1)}%`)}/>`;
    });
    if (!m && wide) {
      const x = S + 34,
        st = Math.min(64, H / d.q.length);
      d.q.forEach((q, j) => {
        const y = (H - st * d.q.length) / 2 + st * (j + 0.5);
        s +=
          `<rect x="${x}" y="${f1(y - st * 0.3)}" width="6" height="${f1(st * 0.6)}" rx="3" fill="${P.s[j]}"/>` +
          T(x + 18, y + 9, q.n, { c: P.ink, w: 800, s: Math.min(30, st * 0.55) }) +
          T(x + 64, y - 1, cut(q.k, W - x - 66, 13), { c: P.ink, w: 600, s: 13 }) +
          T(x + 64, y + 13, cr(q.v), { c: P.mut, s: 11.5 });
      });
    }
    return s;
  },
};

/* Four corners */
D.corners = {
  calc(rows, r) {
    const ds = [...new Set(rows.map((x) => x[r.d]))].sort();
    twoDates(ds);
    const every = [...by(rows, r.n)].map(([k, z]) => {
        const a = z.filter((x) => x[r.d] === ds[0]),
          b = z.filter((x) => x[r.d] === ds.at(-1));
        return { k, v: sum(b, r.v), g: grew(sum(a, r.v), sum(b, r.v)), r: wavg(b, r.r, r.v) };
      }),
      q = every.filter((x) => x.g != null && x.v > 0),
      away = every.length - q.length;
    if (q.length < 2) fail(`Fewer than two of "${N[r.n]}" have ${low(N[r.v])} on both the first and the last date.`);
    const t = q.reduce((s, x) => s + x.v, 0),
      my2 = q.reduce((s, x) => s + x.r * x.v, 0) / t,
      g = rows.filter((x) => x[r.d] === ds[0]),
      had = new Set(q.map((x) => x.k)),
      mx =
        (t /
          sum(
            g.filter((x) => had.has(x[r.n])),
            r.v,
          ) -
          1) *
        100;
    q.forEach((x) => (x.c = (x.g >= mx ? 1 : 0) + (x.r > my2 ? 2 : 0)));
    const w = q.filter((x) => x.c === 1);
    return {
      q,
      mx,
      my2,
      cost: !/loan|lend|advance|yield|earn|invest/i.test(N[r.r] + ' ' + N[r.v]),
      when: span(ds[0], ds.at(-1)),
      say: w.length ? `${w.length} of ${q.length} grow faster than the whole, at a lower rate` : 'No one grows fast at a low rate',
      sub: `The lines are the whole: ${grown(mx)} ${span(ds[0], ds.at(-1))}, at ${pc(my2)}. A bigger bubble is more ${low(N[r.v])}.${away ? ` ${away} without both dates left out.` : ''}`,
    };
  },
  draw(d, W, H, P, m) {
    const l = m ? 2 : 40,
      b = m ? 2 : 38,
      t = 2,
      gx = d.q.map((q) => q.g),
      ry = d.q.map((q) => q.r),
      pad = (a, f) => {
        const lo = Math.min(...a),
          hi = Math.max(...a),
          p = (hi - lo) * f || 1;
        return [lo - p, hi + p];
      },
      [x0, x1] = pad(gx, 0.13),
      [y0, y1] = pad(ry, 0.2),
      X = (v) => l + ((v - x0) / (x1 - x0)) * (W - l),
      Y = (v) => t + ((y1 - v) / (y1 - y0)) * (H - t - b),
      mx = Math.max(...d.q.map((q) => q.v)),
      RM = Math.min(W, H) * 0.085,
      cx = X(d.mx),
      cy = Y(d.my2),
      C = [P.mut, P.s[1], P.bad, P.hi];
    let s = `<rect x="${f1(cx)}" y="${f1(cy)}" width="${f1(W - cx)}" height="${f1(H - b - cy)}" fill="${P.s[1]}" opacity=".1"/><rect x="${l}" y="${t}" width="${f1(cx - l)}" height="${f1(cy - t)}" fill="${P.bad}" opacity=".1"/>`;
    s += `<path d="M${f1(cx)} ${t}V${H - b}M${l} ${f1(cy)}H${W}" stroke="${P.ink}" stroke-width="${m ? 1 : 1.4}"/>`;
    if (!m)
      s += [
        [l + 10, t + 18, d.cost ? 'Slow and costly' : 'Slow, high rate', 'start', 2],
        [W - 10, t + 18, d.cost ? 'Fast but costly' : 'Fast, high rate', 'end', 3],
        [l + 10, H - b - 10, d.cost ? 'Slow but cheap' : 'Slow, low rate', 'start', 0],
        [W - 10, H - b - 10, d.cost ? 'Fast and cheap' : 'Fast, low rate', 'end', 1],
      ]
        .map((q) => T(q[0], q[1], q[2], { c: C[q[4]], w: 700, s: 13, a: q[3] }))
        .join('');
    const pl = [];
    [...d.q]
      .sort((a, z) => z.v - a.v)
      .forEach((q) => {
        const r = Math.max(m ? 2.5 : 5, RM * Math.sqrt(q.v / mx)),
          x = X(q.g),
          y = Y(q.r);
        s += `<circle cx="${f1(x)}" cy="${f1(y)}" r="${f1(r)}" fill="${C[q.c]}" fill-opacity=".8" stroke="${P.bg}" stroke-width="${m ? 0.8 : 1.5}"${tip(`${q.k} · ${q.g.toFixed(1)}% growth · ${pc(q.r)} · ${cr(q.v)}`)}/>`;
        pl.push([q.k, x, y, r]);
      });
    if (!m) {
      const used = pl.map((p) => [p[1] - p[3], p[2] - p[3], p[1] + p[3], p[2] + p[3]]);
      pl.forEach((p) => {
        const w = tw(p[0], 12);
        for (const [x, y] of [
          [p[1] + p[3] + 4, p[2] + 4],
          [p[1] - p[3] - 4 - w, p[2] + 4],
          [p[1] - w / 2, p[2] - p[3] - 5],
          [p[1] - w / 2, p[2] + p[3] + 13],
        ]) {
          const B = [x, y - 10, x + w, y + 2];
          if (B[0] < l || B[2] > W || used.some((u) => u !== used[pl.indexOf(p)] && B[0] < u[2] && B[2] > u[0] && B[1] < u[3] && B[3] > u[1])) continue;
          used.push(B);
          s += T(x, y, p[0], { c: P.ink, w: 600, s: 12, halo: P.bg });
          break;
        }
      });
      const st = nice((x1 - x0) / 7),
        sy = nice((y1 - y0) / 7);
      for (let v = Math.ceil(x0 / st) * st; v <= x1; v += st) s += T(X(v), H - b + 16, (v < 0 ? '−' : '') + +Math.abs(v).toFixed(2) + '%', { c: P.mut, a: 'middle' });
      for (let v = Math.ceil(y0 / sy) * sy; v <= y1; v += sy) s += T(l - 6, Y(v) + 4, +v.toFixed(2) + '%', { c: P.mut, a: 'end' });
      s += T((l + W) / 2, H - 5, `Growth ${d.when}`, { c: P.mut, a: 'middle', s: 11.5 });
    }
    return s;
  },
};

/* Few hold most */
D.share = {
  calc(rows, r, more) {
    const p = more.curve,
      cnt = more.count,
      at = (x) => {
        const i = p.findIndex((q) => q[0] >= x),
          a = p[Math.max(0, i - 1)],
          b = p[i];
        return b[0] === a[0] ? b[1] : a[1] + ((b[1] - a[1]) * (x - a[0])) / (b[0] - a[0]);
      },
      h = p.find((q) => q[1] >= 50);
    return {
      p,
      n: cnt,
      t10: at(10),
      h,
      say: `The biggest 10% hold ${at(10).toFixed(0)}% of the total`,
      sub: `${commas(String(cnt))} names in “${N[r.n]}”, biggest first. If all were equal, the curve would follow the dashed line.`,
    };
  },
  draw(d, W, H, P, m) {
    const l = m ? 4 : 44,
      b = m ? 4 : 40,
      t = 8,
      rr = m ? 4 : 14,
      X = (v) => l + (v / 100) * (W - l - rr),
      Y = (v) => H - b - (v / 100) * (H - b - t),
      g = gid(),
      pts = d.p.map((p) => [X(p[0]), Y(p[1])]);
    let s = `<defs><linearGradient id="${g}" x1="0" x2="1" y1="0" y2="0"><stop offset="0" stop-color="${P.s[0]}" stop-opacity=".75"/><stop offset="1" stop-color="${P.s[0]}" stop-opacity=".1"/></linearGradient></defs>`;
    if (!m)
      [0, 25, 50, 75, 100].forEach(
        (v) =>
          (s +=
            `<path d="M${l} ${f1(Y(v))}H${W - rr}" stroke="${P.grid}"/>` +
            T(l - 8, Y(v) + 4, v + '%', { c: P.mut, a: 'end' }) +
            T(X(v), H - b + 17, v + '%', { c: P.mut, a: 'middle' })),
      );
    s += `<path d="${line(pts)}L${f1(X(100))} ${f1(Y(0))}Z" fill="url(#${g})"/><path d="M${f1(X(0))} ${f1(Y(0))}L${f1(X(100))} ${f1(Y(100))}" stroke="${P.ink2}" stroke-width="${m ? 1 : 1.6}" stroke-dasharray="5 4"/><path d="${line(pts)}" fill="none" stroke="${P.s[0]}" stroke-width="${m ? 2.4 : 4}" stroke-linejoin="round"/>`;
    const mk = (x, y, a, c, dy = 0) => {
      const px = X(x),
        py = Y(y);
      s += `<path d="M${f1(px)} ${f1(Y(0))}V${f1(py)}H${l}" fill="none" stroke="${P.ink}" stroke-width="1.2" stroke-dasharray="2 3"/><circle cx="${f1(px)}" cy="${f1(py)}" r="${m ? 3.4 : 7}" fill="${c}" stroke="${P.bg}" stroke-width="${m ? 1 : 2.2}"/>`;
      if (!m) s += T(px + 15, py + 8 + dy, a[0], { c: P.ink, w: 800, s: 17, halo: P.bg }) + T(px + 15, py + 24 + dy, a[1], { c: P.ink2, s: 12, halo: P.bg });
    };
    mk(10, d.t10, [d.t10.toFixed(0) + '% of the total', 'held by the biggest 10%'], P.hi, d.h[0] > 13 && !m ? Math.max(0, 46 - (Y(d.t10) - Y(d.h[1]))) : 0);
    if (!m) {
      if (d.h[0] > 13) mk(d.h[0], d.h[1], ['Half the total', `held by ${commas(String(Math.round((d.h[0] / 100) * d.n)))} of ${commas(String(d.n))} names`], P.s[0]);
      s += T((l + W) / 2, H - 6, 'Share of names, biggest first', { c: P.mut, a: 'middle', s: 11.5 });
    }
    return s;
  },
};

/* Maturity radar */
D.radar = {
  calc(rows, r) {
    const q = fold(
        rows.filter((x) => x[r.t] >= 0 && x[r.t] <= 365),
        r.g,
        r.v,
        8,
      ),
      G = [...by(q, r.g)].map(([k, z]) => ({ k, z, v: sum(z, r.v) })).sort((a, b) => b.v - a.v),
      n = q.filter((x) => x[r.t] <= 30),
      ones = n.filter((x) => !x._n),
      b = ones.length ? ones.reduce((m, x) => (x[r.v] > m[r.v] ? x : m)) : null,
      cnt = (z) => z.reduce((s, x) => s + (x._n ?? 1), 0),
      late = rows.filter((x) => x[r.t] < 0),
      far = rows.filter((x) => x[r.t] > 365),
      left = cnt(q) - q.filter((x) => !x._n).length;
    if (!q.length) fail(`Nothing in "${N[r.t]}" falls within the next 365 days.`);
    return {
      G: G.map((g) => ({ k: g.k, v: g.v, z: g.z.filter((x) => !x._n).map((x) => ({ t: x[r.t], v: x[r.v], n: x[r.n] })) })),
      s: sum(n, r.v),
      mx: q.reduce((m, x) => (x._n ? m : Math.max(m, x[r.v])), 1e-9),
      say: n.length ? `${cr(sum(n, r.v))} lands within 30 days, in ${many(cnt(n), 'dot')}` : 'Nothing lands within 30 days',
      sub: `A dot is one ${low(N[r.n])}, nearer the middle is sooner.${b ? ` Biggest within 30 days: ${b[r.n]}, ${cr(b[r.v])}.` : ''}${left ? ` The ${commas(String(q.length - q.filter((x) => x._n).length))} largest dots are drawn.` : ''}${late.length ? ` ${cr(sum(late, r.v))} already past its date is left out.` : ''}${far.length ? ` ${cr(sum(far, r.v))} is later than a year.` : ''}`,
    };
  },
  draw(d, W, H, P, m) {
    const R0 = Math.min(W, H) / 2 - (m ? 4 : 24),
      cx = W / 2,
      cy = H / 2,
      n = d.G.length,
      rr = (t) => R0 * (0.05 + 0.95 * Math.pow(t / 365, 0.55));
    let s = '';
    [365, 180, 90, 30].forEach(
      (t, i) =>
        (s += `<circle cx="${cx}" cy="${cy}" r="${f1(rr(t))}" fill="${i === 3 ? P.bad : P.s[0]}" fill-opacity="${i === 3 ? 0.2 : 0.055}" stroke="${i === 3 ? P.bad : P.grid}"/>`),
    );
    d.G.forEach((g, i) => {
      const a = (i / n) * 6.28319 - 1.5708,
        w = 6.28319 / n;
      s += `<path d="M${cx} ${cy}L${pt(cx, cy, R0, a)}" stroke="${P.grid}"/>`;
      g.z.forEach((q, j) => {
        const u = ((j * 0.618034) % 1) * 0.84 + 0.08,
          r = rr(q.t),
          z = Math.max(m ? 1 : 2, (m ? 4 : R0 * 0.055) * Math.sqrt(q.v / d.mx));
        s += `<circle cx="${f1(cx + r * Math.cos(a + u * w))}" cy="${f1(cy + r * Math.sin(a + u * w))}" r="${f1(z)}" fill="${q.t <= 30 ? P.bad : P.s[0]}" fill-opacity=".85" stroke="${P.bg}" stroke-width="${m ? 0.4 : 1}"${tip(`${q.n} · ${g.k} · ${q.t} days · ${cr(q.v)}`)}/>`;
      });
      if (!m) {
        const c = a + w / 2,
          C = Math.cos(c),
          an = C > 0.2 ? 'start' : C < -0.2 ? 'end' : 'middle',
          X = cx + (R0 + 12) * C,
          Y = cy + (R0 + 12) * Math.sin(c) - (Math.sin(c) < -0.2 ? 12 : 0);
        s +=
          T(X, Y, cut(g.k, an === 'middle' ? 160 : cx - R0 - 14 + R0 * (1 - Math.abs(C)), 12.5), { c: P.ink, w: 700, s: 12.5, a: an }) +
          (an === 'middle' ? '' : T(X, Y + 14, cr(g.v), { c: P.mut, a: an }));
      }
    });
    if (!m)
      [
        [30, '30 days'],
        [90, '90'],
        [180, '180'],
        [365, '365'],
      ].forEach(([t, l]) => (s += T(cx + 3, cy - rr(t) + 12, l, { c: t === 30 ? P.bad : P.ink2, w: 700, s: 10.5, halo: P.bg })));
    return s;
  },
};

/* Growth tiles */
D.tiles = {
  calc(rows, r) {
    const ds = [...new Set(rows.map((x) => x[r.d]))].sort();
    twoDates(ds);
    rows = fold(rows, r.n, r.v, 30);
    const q = [...by(rows, r.n)]
        .map(([k, z]) => {
          const a = sum(
              z.filter((x) => x[r.d] === ds[0]),
              r.v,
            ),
            v = sum(
              z.filter((x) => x[r.d] === ds.at(-1)),
              r.v,
            );
          return { k, v, g: grew(a, v) };
        })
        .filter((x) => x.v > 0)
        .sort((a, b) => b.v - a.v),
      dn = q.filter((x) => x.g != null && x.g < 0),
      t = q.reduce((s, x) => s + x.v, 0);
    if (!q.length) fail(`"${N[r.v]}" adds up to nothing on the last date.`);
    return {
      q,
      mx: Math.max(1e-9, ...q.map((x) => Math.abs(x.g ?? 0))),
      t,
      say: dn.length
        ? `${dn.length} of ${q.length} shrank, and they hold ${((dn.reduce((s, x) => s + x.v, 0) / t) * 100).toFixed(0)}% of the total`
        : `None of the ${q.length} shrank ${span(ds[0], ds.at(-1))}`,
      sub: `A bigger tile is more ${low(N[r.v])} at ${dm(ds.at(-1))} ${ds.at(-1).slice(0, 4)}. Green grew since ${my(ds[0])}, red shrank.`,
    };
  },
  draw(d, W, H, P, m) {
    const g = m ? 1 : 2;
    return squarify(d.q, 0, 0, W, H)
      .map((o) => {
        const f = Math.pow(Math.min(1, Math.abs(o.g ?? 0) / Math.min(30, d.mx)), 0.65),
          c = mix(P.land, o.g < 0 ? P.bad : P.s[1], 0.22 + 0.78 * f),
          z = Math.max(11, Math.min(26, Math.sqrt(o.w * o.h) / 6)),
          dark = f > 0.55,
          ns = Math.max(9.5, Math.min(z, 16, (16 * (o.w - 18)) / tw(o.k, 16))),
          pd = o.w < 70 ? 7 : 12;
        return (
          `<rect x="${f1(o.x + g)}" y="${f1(o.y + g)}" width="${f1(o.w - 2 * g)}" height="${f1(o.h - 2 * g)}" rx="${m ? 2 : 6}" fill="${c}"${tip(`${o.k} · ${cr(o.v)} · ${grown(o.g)}`)}/>` +
          (m || o.w < 44 || o.h < 40
            ? ''
            : T(o.x + pd, o.y + 12 + z * 0.7, cut(o.k, o.w - pd - 4, ns), { c: dark ? P.bg : P.ink, w: 600, s: ns }) +
              T(o.x + pd, o.y + 16 + z * 0.7 + z, grown(o.g), { c: dark ? P.bg : P.ink, w: 800, s: z }) +
              (o.h > 92 ? T(o.x + pd, o.y + o.h - 14, cr(o.v), { c: dark ? P.bg : P.ink, s: 12 }) : ''))
        );
      })
      .join('');
  },
};

/* Limit rings */
D.rings = {
  calc(rows, r) {
    const nil = rows.find((x) => !(x[r.c] > 0));
    if (nil) fail(`"${N[r.c]}" of “${nil[r.n]}” is zero or below, so its share can't be worked out.`);
    const all = rows.map((x) => ({ k: x[r.n], u: x[r.u], c: x[r.c], p: (x[r.u] / x[r.c]) * 100 })).sort((a, b) => b.p - a.p),
      q = all.slice(0, 6),
      h = q.filter((x) => x.p >= 80);
    return {
      q,
      say: `${q[0].k} is ${q[0].p.toFixed(0)}% used, the tightest of ${all.length}`,
      sub: `A closed ring is full. Amber starts at 80%, red at 100%.${all.length > 6 ? ` The 6 tightest of ${all.length} are drawn.` : ''}`,
    };
  },
  draw(d, W, H, P, m) {
    const wide = !m && W > 330,
      R0 = Math.min(wide ? (W - 238) / 2 : W / 2, H / 2) - 4,
      cx = m || !wide ? W / 2 : R0 + 6,
      cy = H / 2,
      n = d.q.length,
      st = (R0 * 0.8) / n,
      w = st * 0.76;
    let s = '';
    const col = (q) => (q.p >= 100 ? P.bad : q.p >= 80 ? P.hi : P.s[0]);
    d.q.forEach((q, i) => {
      const r = R0 - st * i - w / 2,
        a = Math.max(0.001, Math.min(0.9999, q.p / 100)) * 6.28319 - 1.5708;
      s += `<circle cx="${cx}" cy="${cy}" r="${f1(r)}" fill="none" stroke="${P.land}" stroke-width="${f1(w)}"/><path d="M${pt(cx, cy, r, -1.5708)}A${f1(r)} ${f1(r)} 0 ${q.p > 50 ? 1 : 0} 1 ${pt(cx, cy, r, a)}" fill="none" stroke="${col(q)}" stroke-width="${f1(w)}" stroke-linecap="round"${tip(`${q.k} · ${cr(q.u)} of ${cr(q.c)}`)}/>`;
    });
    if (!m && wide) {
      const x = 2 * R0 + 30,
        h = Math.min(64, H / n);
      d.q.forEach((q, i) => {
        const y = (H - h * n) / 2 + h * (i + 0.5);
        s +=
          T(x, y + 9, q.p.toFixed(0) + '%', { c: q.p >= 80 ? col(q) : P.ink, w: 800, s: Math.min(28, h * 0.46) }) +
          T(x + 68, y - 1, cut(q.k, W - x - 68, 13), { c: P.ink, w: 600, s: 13 }) +
          T(x + 68, y + 14, `${cr(q.u)} of ${cr(q.c)}`, { c: P.mut, s: 11.5 });
      });
    }
    return s;
  },
};

/* Payment clock */
D.payclock = {
  calc(rows, r) {
    const D = [...new Set(rows.map((x) => x[r.d]))];
    if (D.length > 7) fail(`"${N[r.d]}" has ${D.length} different values. It must hold days of the week.`);
    const off = rows.find((x) => !(x[r.h] >= 0 && x[r.h] < 24));
    if (off) fail(`"${N[r.h]}" holds ${off[r.h]}. An hour is from 0 to 23.`);
    const Hh = [...new Set(rows.map((x) => x[r.h]))].sort((a, b) => a - b),
      w = rows.reduce((m, x) => (x[r.v] > m[r.v] ? x : m)),
      hr = (h) => (h % 12 || 12) + (h < 12 ? ' am' : ' pm'),
      full = (x) => DAYS.find((y) => y.startsWith(x)) ?? x;
    return {
      D,
      Hh,
      V: D.map((q) =>
        Hh.map((h) =>
          sum(
            rows.filter((x) => x[r.d] === q && x[r.h] === h),
            r.v,
          ),
        ),
      ),
      mx: w[r.v],
      wd: w[r.d],
      wh: w[r.h],
      hr,
      say: `${full(w[r.d])} at ${hr(w[r.h])} is the peak: ${cr(w[r.v])}`,
      sub: `${N[r.v]} by hour of the day. The inner ring is ${full(D[0])}, the outer ring ${full(D.at(-1))}.`,
    };
  },
  draw(d, W, H, P, m) {
    const R0 = Math.min(W, H) / 2 - (m ? 4 : 24),
      cx = W / 2,
      cy = H / 2,
      r0 = R0 * 0.26,
      n = d.D.length,
      k = d.Hh.length,
      st = (R0 - r0) / n,
      gap = 0.5,
      A = (i) => -1.5708 + gap / 2 + (i / k) * (6.28319 - gap);
    let s = '',
      hi = '';
    d.V.forEach((q, i) => {
      q.forEach((v, j) => {
        const on = d.D[i] === d.wd && d.Hh[j] === d.wh,
          p = `<path d="${wedge(cx, cy, r0 + i * st + 1, r0 + (i + 1) * st - 1, A(j) + 0.012, A(j + 1) - 0.012)}" fill="${ramp(P.seq, Math.pow(Math.max(0, v) / d.mx, 0.85))}"${on ? ` stroke="${P.hi}" stroke-width="${m ? 1.6 : 3.5}"` : ''}${tip(`${d.D[i]} ${d.hr(d.Hh[j])} · ${cr(v)}`)}/>`;
        if (on) hi = p;
        else s += p;
      });
      if (!m) s += T(cx, cy - r0 - (i + 0.5) * st + 4, String(d.D[i]).slice(0, 3), { c: P.ink, w: 600, s: 10.5, a: 'middle' });
    });
    s += hi;
    if (!m)
      d.Hh.forEach((h, j) => {
        const a = (A(j) + A(j + 1)) / 2,
          C = Math.cos(a);
        s += T(cx + (R0 + 10) * C, cy + (R0 + 12) * Math.sin(a) + 4, d.hr(h), {
          c: h === d.wh ? P.ink : P.ink2,
          w: h === d.wh ? 800 : 500,
          s: 12,
          a: C > 0.25 ? 'start' : C < -0.25 ? 'end' : 'middle',
        });
      });
    return s;
  },
};

/* Bond timeline */
D.bonds = {
  calc(rows, r) {
    if (rows.length > 300) fail(`There are ${rows.length} bubbles, too many to read. Pick a column with fewer names, or filter the table.`);
    const q = rows
        .map((x) => {
          const [y, mo] = x[r.d].split('-').map(Number);
          return { n: x[r.n], d: x[r.d], t: y + (mo - 1) / 12, r: x[r.r], v: x[r.v] };
        })
        .sort((a, b) => a.t - b.t),
      Y = [
        ...by(
          q.map((x) => ({ y: Math.floor(x.t), v: x.v })),
          'y',
        ),
      ].map(([y, z]) => ({ y, v: sum(z, 'v') })),
      w = Y.reduce((m, x) => (x.v > m.v ? x : m)),
      t = sum(q, 'v'),
      a = q.reduce((s, x) => s + x.r * x.v, 0) / t;
    return {
      q,
      Y,
      w,
      t,
      a,
      say: `${w.y} has the most coming due: ${cr(w.v)} of ${cr(t)}`,
      sub: `A bubble is one ${low(N[r.n])}, sized by ${low(N[r.v])}. The dashed line is the average ${low(N[r.r])}, ${pc(a)}.`,
    };
  },
  draw(d, W, H, P, m) {
    const l = m ? 8 : 48,
      rr = 12,
      t = m ? 10 : 14,
      b = m ? 24 : 78,
      mv = Math.max(...d.q.map((q) => q.v)),
      RM = Math.min(W * 0.045, H * 0.09),
      big = (q) => RM * Math.sqrt(q.v / mv),
      lo = Math.min(...d.q.map((q) => q.r)),
      hi = Math.max(...d.q.map((q) => q.r)),
      // room over and under the line of rates for the largest bubble
      pad = Math.max(0.8, ((hi - lo) * RM) / Math.max(1, H - t - b - 2 * RM)),
      r0 = lo - pad,
      r1 = hi + pad,
      Y = (v) => t + ((r1 - v) / (r1 - r0)) * (H - t - b);
    let x0 = Math.floor(d.q[0].t),
      x1 = Math.ceil(d.q.at(-1).t + 0.3),
      s = '';
    const X = (v) => l + ((v - x0) / (x1 - x0)) * (W - l - rr);
    // another year at an end where a bubble would reach past the edge
    for (let go = 0; go < 20 && d.q.some((q) => X(q.t) + big(q) > W - 2); go++) x1++;
    for (let go = 0; go < 20 && d.q.some((q) => X(q.t) - big(q) < 2); go++) x0--;
    const sv = nice((r1 - r0) / 7);
    if (!m)
      for (let v = Math.ceil(r0 / sv) * sv; v <= r1; v += sv)
        s += `<path d="M${l} ${f1(Y(v))}H${W - rr}" stroke="${P.grid}"/>` + T(l - 8, Y(v) + 4, +v.toFixed(2) + '%', { c: P.mut, a: 'end' });
    const base = H - b;
    s += `<path d="M${l} ${f1(Y(d.a))}H${W - rr}" stroke="${P.ink}" stroke-dasharray="5 4" stroke-width="${m ? 1 : 1.5}"/>`;
    d.q.forEach((q) => {
      const r = big(q),
        on = Math.floor(q.t) === d.w.y;
      s += `<path d="M${f1(X(q.t))} ${base}V${f1(Y(q.r))}" stroke="${on ? P.hi : P.s[0]}" stroke-width="${m ? 1 : 1.6}" opacity=".5"/><circle cx="${f1(X(q.t))}" cy="${f1(Y(q.r))}" r="${f1(r)}" fill="${on ? P.hi : P.s[0]}" fill-opacity=".85" stroke="${P.bg}" stroke-width="${m ? 0.8 : 2}"${tip(`${q.n} · ${my(q.d)} · ${pc(q.r)} · ${cr(q.v)}`)}/>`;
      if (!m && r > 15) s += T(X(q.t), Y(q.r) + 4, num(q.v).replace('.0', ''), { c: P.bg, w: 700, s: 11.5, a: 'middle' });
    });
    const my2 = d.w.v,
      bh = m ? 18 : 36,
      y0 = base + (m ? 2 : 4);
    s += `<path d="M${l} ${base}H${W - rr}" stroke="${P.ink}"/>`;
    d.Y.forEach((q) => {
      const w = X(q.y + 1) - X(q.y);
      s += `<rect x="${f1(X(q.y) + 2)}" y="${y0}" width="${f1(w - 4)}" height="${f1((bh * q.v) / my2)}" rx="2" fill="${q === d.w ? P.hi : P.s[0]}" opacity="${q === d.w ? 1 : 0.45}"${tip(`${q.y} · ${cr(q.v)}`)}/>`;
      if (!m) s += T(X(q.y) + w / 2, y0 + (bh * q.v) / my2 + 13, num(q.v).replace('.0', ''), { c: P.ink2, a: 'middle', w: q === d.w ? 700 : 400 });
    });
    const ey = Math.ceil((x1 - x0) / 14);
    if (!m) for (let y = x0; y < x1; y += ey) s += T((X(y) + X(y + 1)) / 2, H - 5, y, { c: P.ink, w: y === d.w.y ? 700 : 500, a: 'middle', s: 12 });
    return s;
  },
};

/* Profit tree */
D.tree = {
  calc(rows, r) {
    const N1 = rows.map((x) => ({ k: x[r.n], p: x[r.p], v: x[r.v] ?? 0, b: x[r.b] ?? 0, d: (x[r.v] ?? 0) - (x[r.b] ?? 0) }));
    const roots = N1.filter((x) => !x.p || !N1.some((y) => y.k === x.p));
    if (roots.length !== 1)
      fail(
        `There must be one item at the top, and ${roots.length || 'none'} ${
          roots.length > 1
            ? `are: ${roots
                .slice(0, 4)
                .map((x) => x.k)
                .join(', ')}`
            : 'is'
        }. Every other row needs its parent in "${N[r.p]}".`,
      );
    let row = 0,
      seen = 0;
    const walk = (n, c) => {
      seen++;
      n.c = c;
      n.ch = N1.filter((x) => x.p === n.k && x !== n);
      n.ch.forEach((x) => walk(x, c + 1));
      if (n.ch.length)
        [
          ['v', r.v],
          ['b', r.b],
        ].forEach(([q, col]) => {
          const t = sum(n.ch, q);
          if (Math.abs(t - n[q]) > Math.max(0.06, Math.abs(n[q]) * 0.005))
            fail(`The tree does not add up: “${n.k}” is ${cr(n[q])} in "${N[col]}", but its parts come to ${cr(t)}.`);
        });
      n.r = n.ch.length ? (n.ch[0].r + n.ch.at(-1).r) / 2 : row++;
    };
    const root = roots[0];
    walk(root, 0);
    if (seen !== N1.length) fail(`Some items are parts of each other in "${N[r.p]}", so they have no place in the tree.`);
    if (row > 24) fail(`The tree has ${row} ends, too many to read. Keep it to 24.`);
    const lf = N1.filter((x) => !x.ch.length),
      up = lf.reduce((m, x) => (x.d > m.d ? x : m)),
      dn = lf.reduce((m, x) => (x.d < m.d ? x : m));
    if (N1.length < 2) fail('A tree needs an item at the top and its parts.');
    return {
      N: N1,
      rows: row,
      cols: Math.max(...N1.map((x) => x.c)) + 1,
      up,
      dn,
      say: `${root.k} ${root.d >= 0 ? 'rose' : 'fell'} ${cr(Math.abs(root.d))}${up.d > 0 ? `. ${up.k} helped most` : ''}${dn.d < 0 ? `${up.d > 0 ? ', ' : '. '}${lowv(dn.k)} hurt most` : ''}`,
      sub: `Each box is the sum of the boxes to its right. The small figure is the change from ${low(N[r.b])} to ${low(N[r.v])}.`,
    };
  },
  draw(d, W, H, P, m) {
    const cw = W / d.cols,
      bw = cw * 0.82,
      rh = H / d.rows,
      bh = Math.min(m ? 30 : 66, rh * 0.82),
      X = (n) => (n.c * (W - bw)) / (d.cols - 1),
      Y = (n) => (n.r + 0.5) * rh,
      mx = Math.max(...d.N.map((n) => Math.abs(n.v))),
      K = Math.min(m ? 12 : 34, rh * 0.5) / mx;
    let s = '';
    d.N.forEach((n) =>
      n.ch.forEach((c) => {
        const a = X(n) + bw,
          b = X(c),
          h = (a + b) / 2;
        s += `<path d="M${f1(a)} ${f1(Y(n))}C${f1(h)} ${f1(Y(n))} ${f1(h)} ${f1(Y(c))} ${f1(b)} ${f1(Y(c))}" fill="none" stroke="${c.v < 0 ? P.bad : P.s[0]}" stroke-width="${f1(Math.max(1.5, Math.abs(c.v) * K))}" opacity=".3"/>`;
      }),
    );
    d.N.forEach((n) => {
      const root = !n.c,
        x = X(n),
        y = Y(n) - bh / 2,
        good = n.d >= 0,
        c = n.v < 0 ? P.bad : P.s[0],
        two = bh > 48;
      s += `<rect x="${f1(x)}" y="${f1(y)}" width="${f1(bw)}" height="${f1(bh)}" rx="${m ? 3 : 8}" fill="${root ? P.s[0] : P.bg}" stroke="${root ? P.s[0] : c}" stroke-width="${m ? 1 : 1.6}"${tip(`${n.k} · ${cr(n.v)}, was ${cr(n.b)}`)}/>`;
      if (m) s += `<rect x="${f1(x + 5)}" y="${f1(Y(n) - 2)}" width="${f1((bw - 10) * Math.max(0.2, Math.abs(n.v) / mx))}" height="4" rx="2" fill="${root ? P.bg : c}"/>`;
      else {
        const i = root ? P.on : P.ink,
          dt = (good ? '▲ ' : '▼ ') + num(Math.abs(n.d));
        s +=
          T(x + 11, y + (two ? 18 : bh / 2 - 3), cut(n.k, bw - 14, two ? 12 : 11), { c: root ? P.on : P.ink2, s: two ? 12 : 11, w: 600 }) +
          T(x + 11, y + (two ? 41 : bh / 2 + 12), num(n.v).replace('.0', ''), { c: i, w: 800, s: two ? 20 : bh < 38 ? 13 : 15 }) +
          (two
            ? T(x + 11, y + 57, dt, { c: root ? P.on : good ? P.s[1] : P.bad, s: 11.5, w: 600 })
            : T(x + bw - 9, y + bh / 2 + 12, dt, { c: root ? P.on : good ? P.s[1] : P.bad, s: 11, w: 600, a: 'end' }));
      }
    });
    return s;
  },
};

/* Branch comets */
D.comets = {
  calc(rows, r) {
    const q = rows.map((x) => {
        const o = { k: x[r.n], x0: x[r.a], x1: x[r.b], y0: x[r.c], y1: x[r.d] };
        o.s = o.x1 <= o.x0 && o.y1 <= o.y0 ? 1 : o.x1 > o.x0 && o.y1 > o.y0 ? 2 : 0;
        return o;
      }),
      g = q.filter((o) => o.s === 1).length,
      b = q.filter((o) => o.s === 2).length;
    const cl = (c) => N[c].replace(/ (Now|After|This Year)$/i, ''),
      w = q.find((o) => [o.x0, o.x1, o.y0, o.y1].some((v) => v == null));
    if (w) fail(`${w.k} has a blank in one of the four columns.`);
    if (q.length > 60) fail(`There are ${q.length} comets, too many to read. Filter the table to 60 or fewer.`);
    return {
      q,
      xl: cl(r.b),
      yl: cl(r.d),
      say: `${g} of ${q.length} went down on both, ${b} went up on both`,
      sub: 'The tail is before, the head is now. Green went down on both, red went up on both.',
    };
  },
  draw(d, W, H, P, m) {
    const l = m ? 4 : 44,
      b = m ? 4 : 38,
      t = 10,
      e = (a, f) => {
        const lo = Math.min(...a),
          hi = Math.max(...a);
        const p = (hi - lo) * f || 1;
        return [lo - p, hi + p];
      },
      [x0, x1] = e(
        d.q.flatMap((q) => [q.x0, q.x1]),
        0.09,
      ),
      [y0, y1] = e(
        d.q.flatMap((q) => [q.y0, q.y1]),
        0.08,
      ),
      X = (v) => l + ((v - x0) / (x1 - x0)) * (W - l),
      Y = (v) => t + ((y1 - v) / (y1 - y0)) * (H - t - b),
      hr = m ? 3.6 : 8,
      C = [P.mut, P.s[1], P.bad];
    let s = '<defs>',
      q2 = '';
    const sx = nice((x1 - x0) / 6),
      sy = nice((y1 - y0) / 6);
    if (!m) {
      for (let v = Math.ceil(x0 / sx) * sx; v <= x1; v += sx)
        q2 += `<path d="M${f1(X(v))} ${t}V${H - b}" stroke="${P.grid}"/>` + T(X(v), H - b + 16, fig(v, 'b'), { c: P.mut, a: 'middle' });
      for (let v = Math.ceil(y0 / sy) * sy; v <= y1; v += sy)
        q2 += `<path d="M${l} ${f1(Y(v))}H${W}" stroke="${P.grid}"/>` + T(l - 7, Y(v) + 4, fig(v, 'd'), { c: P.mut, a: 'end' });
      q2 +=
        T((l + W) / 2, H - 5, d.xl, { c: P.mut, a: 'middle', s: 11.5 }) +
        `<g transform="translate(11 ${f1(H / 2 - 14)}) rotate(-90)">${T(0, 0, d.yl, { c: P.mut, a: 'middle', s: 11.5 })}</g>`;
    }
    const heads = d.q.map((q) => [X(q.x1), Y(q.y1)]);
    d.q.forEach((q, i) => {
      const g = gid(),
        a = [X(q.x0), Y(q.y0)],
        h = heads[i],
        L = Math.hypot(h[0] - a[0], h[1] - a[1]) || 1,
        nx = (-(h[1] - a[1]) / L) * hr,
        ny = ((h[0] - a[0]) / L) * hr;
      s += `<linearGradient id="${g}" gradientUnits="userSpaceOnUse" x1="${f1(a[0])}" y1="${f1(a[1])}" x2="${f1(h[0])}" y2="${f1(h[1])}"><stop offset="0" stop-color="${C[q.s]}" stop-opacity=".06"/><stop offset="1" stop-color="${C[q.s]}" stop-opacity=".8"/></linearGradient>`;
      q2 += `<path d="M${f1(a[0])} ${f1(a[1])}L${f1(h[0] + nx)} ${f1(h[1] + ny)}L${f1(h[0] - nx)} ${f1(h[1] - ny)}Z" fill="url(#${g})"/><circle cx="${f1(h[0])}" cy="${f1(h[1])}" r="${hr}" fill="${C[q.s]}" stroke="${P.bg}" stroke-width="${m ? 0.8 : 2}"${tip(`${q.k} · ${d.xl} ${fig(q.x0, 'a')} to ${fig(q.x1, 'b')} · ${d.yl} ${fig(q.y0, 'c')} to ${fig(q.y1, 'd')}`)}/>`;
    });
    if (!m) {
      const used = heads.map((h) => [h[0] - hr, h[1] - hr, h[0] + hr, h[1] + hr]);
      d.q.forEach((q, i) => {
        const h = heads[i],
          w = tw(q.k, 12) + 4;
        for (const [x, y] of [
          [h[0] + 15, h[1] + 4],
          [h[0] - 11 - w, h[1] + 4],
          [h[0] - w / 2, h[1] - 13],
          [h[0] - w / 2, h[1] + 21],
        ]) {
          const B = [x, y - 11, x + w, y + 3];
          if (B[0] < l || B[2] > W || used.some((u, j) => j !== i && B[0] < u[2] && B[2] > u[0] && B[1] < u[3] && B[3] > u[1])) continue;
          used.push(B);
          q2 += T(x, y, q.k, { c: P.ink, w: 600, s: 12, halo: P.bg });
          break;
        }
      });
    }
    return s + '</defs>' + q2;
  },
};

/* Cash tide */
D.tide = {
  calc(rows, r) {
    const m = new Map();
    [...rows]
      .sort((a, b) => (a[r.d] < b[r.d] ? -1 : 1))
      .forEach((x) => {
        const [y, mo, d] = x[r.d].split('-').map(Number),
          D = new Date(y, mo - 1, d),
          k = iso(new Date(y, mo - 1, d - D.getDay()));
        if (!m.has(k)) m.set(k, { k, i: 0, o: 0, n: 0 });
        const w = m.get(k);
        w.n++;
        w.i += x[r.i] ?? 0;
        w.o += (x[r.i] ?? 0) - (x[r.n] ?? 0);
      });
    const al = [...m.values()],
      fd = Math.max(...al.map((w) => w.n)),
      q = al.length > 3 ? al.filter((w, i) => (i && i < al.length - 1) || w.n === fd) : al,
      bad = q.filter((w) => w.o > w.i);
    const odd = q.find((w) => w.o < 0 || w.i < 0);
    if (odd) fail(`In the week of ${dm(odd.k)} "${N[r.n]}" is larger than "${N[r.i]}", so what went out would be below zero. Check the two columns.`);
    if (q.length < 3) fail('This design needs at least three weeks of dates.');
    let c = 0,
      best = 0;
    q.forEach((w) => {
      c = w.o > w.i ? c + 1 : 0;
      best = Math.max(best, c);
    });
    const w = q.reduce((a, x) => (x.i - x.o < a.i - a.o ? x : a));
    return {
      q,
      w,
      say: bad.length
        ? `More went out than in during ${bad.length} of ${q.length} weeks${best > 1 ? `, ${best} in a row at worst` : ''}`
        : `More came in than went out in all ${q.length} weeks`,
      sub: `Whole weeks: money in above the line, money out below, bars for the difference. ${w.i < w.o ? 'Worst' : 'Lowest'} was the week of ${dm(w.k)}: ${cr(w.i - w.o)}.`,
    };
  },
  draw(d, W, H, P, m) {
    const l = m ? 2 : 48,
      b = m ? 2 : 24,
      t = m ? 2 : 22,
      n = d.q.length,
      mx = Math.max(...d.q.flatMap((q) => [q.i, q.o])) * 1.04,
      y0 = t + (H - t - b) / 2,
      k = (H - t - b) / 2 / mx,
      g = gid(),
      bw = ((W - l) / n) * 0.5,
      X = (i) => l + (i / (n - 1)) * (W - l - Math.max(4, bw / 2 + 2));
    const up = d.q.map((q, i) => [X(i), y0 - q.i * k]),
      dn = d.q.map((q, i) => [X(i), y0 + q.o * k]);
    let s = `<defs><linearGradient id="${g}" x1="0" x2="0" y1="0" y2="1"><stop offset="0" stop-color="${P.s[0]}" stop-opacity=".75"/><stop offset="1" stop-color="${P.s[0]}" stop-opacity=".12"/></linearGradient><linearGradient id="${g}b" x1="0" x2="0" y1="1" y2="0"><stop offset="0" stop-color="${P.s[2]}" stop-opacity=".75"/><stop offset="1" stop-color="${P.s[2]}" stop-opacity=".12"/></linearGradient></defs>`;
    s += `<path d="${mono(up)}L${f1(X(n - 1))} ${f1(y0)}L${l} ${f1(y0)}Z" fill="url(#${g})"/><path d="${mono(dn)}L${f1(X(n - 1))} ${f1(y0)}L${l} ${f1(y0)}Z" fill="url(#${g}b)"/><path d="${mono(up)}" fill="none" stroke="${P.s[0]}" stroke-width="${m ? 1.4 : 2.4}"/><path d="${mono(dn)}" fill="none" stroke="${P.s[2]}" stroke-width="${m ? 1.4 : 2.4}"/>`;
    d.q.forEach((q, i) => {
      const v = q.i - q.o,
        h = Math.abs(v) * k;
      s += `<rect x="${f1(X(i) - bw / 2)}" y="${f1(v > 0 ? y0 - h : y0)}" width="${f1(bw)}" height="${f1(Math.max(1, h))}" rx="1.5" fill="${v < 0 ? P.bad : P.ink}"/>`;
      if (!m)
        s += `<rect x="${f1(X(i) - bw)}" y="${t}" width="${f1(bw * 2)}" height="${H - t - b}" fill="transparent"${tip(`Week of ${dm(q.k)} · in ${cr(q.i)} · out ${cr(q.o)} · net ${sg(v)}${unit()}`)}/>`;
    });
    s += `<path d="M${l} ${f1(y0)}H${W}" stroke="${P.ink}" stroke-width="1"/>`;
    if (!m) {
      s += key(
        l,
        12,
        [
          [P.s[0], 'In'],
          [P.s[2], 'Out'],
          [P.ink, 'More in'],
          [P.bad, 'More out'],
        ],
        P,
      );
      const st = nice(mx / 2.4);
      for (let v = st; v <= mx; v += st) s += T(l - 7, y0 - v * k + 4, num(v), { c: P.mut, a: 'end' }) + T(l - 7, y0 + v * k + 4, num(v), { c: P.mut, a: 'end' });
      let lm = '';
      d.q.forEach((q, i) => {
        const M = MON[+q.k.slice(5, 7) - 1];
        if ((M !== lm && i && n < 60) || (M !== lm && i && 'JanAprJulOct'.includes(M))) s += T(X(i), H - 6, M, { c: P.mut, a: 'middle' });
        lm = M;
      });
    }
    return s;
  },
};

/* Rate corridor */
D.corridor = {
  calc(rows, r) {
    const q = rows.map((x) => ({ d: x[r.d], v: x[r.v], f: x[r.f], c: x[r.c] })).sort((a, b) => (a.d < b.d ? -1 : 1)),
      o = q.filter((x) => x.v > x.c || x.v < x.f),
      z = q.at(-1),
      up = q.find((x) => x.f > x.c),
      p = pace(q.map((x) => x.d));
    if (up) fail(`On ${dm(up.d)} ${up.d.slice(0, 4)} "${N[r.f]}" is higher than "${N[r.c]}". Swap the two columns.`);
    if (q.length < 2) fail(`"${N[r.d]}" has one date only.`);
    return {
      q,
      o,
      z,
      p,
      say: o.length ? `${N[r.v]} left the band in ${o.length} of ${q.length} ${p}s, last in ${my(o.at(-1).d)}` : `${N[r.v]} never left the band`,
      sub: `The band runs from “${N[r.f]}” to “${N[r.c]}”. ${N[r.v]} was last ${pc(z.v)}, between ${pc(z.f)} and ${pc(z.c)}.`,
    };
  },
  draw(d, W, H, P, m) {
    const l = m ? 2 : 42,
      rr = m ? 2 : 92,
      t = 8,
      b = m ? 4 : 26,
      n = d.q.length,
      lo = Math.min(...d.q.map((q) => Math.min(q.v, q.f))) - 0.5,
      hi = Math.max(...d.q.map((q) => Math.max(q.v, q.c))) + 0.4,
      X = (i) => l + (i / (n - 1)) * (W - l - rr),
      Y = (v) => t + ((hi - v) / (hi - lo)) * (H - t - b),
      step = (k) => d.q.map((q, i) => (i ? `H${f1(X(i))}V${f1(Y(q[k]))}` : `M${f1(X(0))} ${f1(Y(q[k]))}`)).join(''),
      g = gid();
    let back = '';
    const F = d.q.map((q, i) => [X(i), Y(q.f)]);
    for (let i = n - 1; i > 0; i--) back += `L${f1(F[i][0])} ${f1(F[i][1])}L${f1(F[i][0])} ${f1(F[i - 1][1])}`;
    back += `L${f1(F[0][0])} ${f1(F[0][1])}Z`;
    let s = '';
    if (!m)
      for (let sv = nice((hi - lo) / 5), v = Math.ceil(lo / sv) * sv; v <= hi; v += sv)
        s += `<path d="M${l} ${f1(Y(v))}H${W - rr}" stroke="${P.grid}"/>` + T(l - 7, Y(v) + 4, +v.toFixed(2) + '%', { c: P.mut, a: 'end' });
    s += `<path d="${step('c')}${back}" fill="${P.s[0]}" opacity=".15"/><path d="${step('c')}" fill="none" stroke="${P.s[0]}" stroke-width="${m ? 1 : 1.6}"/><path d="${step('f')}" fill="none" stroke="${P.s[0]}" stroke-width="${m ? 1 : 1.6}"/><path d="${line(d.q.map((q, i) => [X(i), Y(q.v)]))}" fill="none" stroke="${P.ink}" stroke-width="${m ? 1.4 : 2.2}" stroke-linejoin="round"/>`;
    d.q.forEach((q, i) => {
      const o = q.v > q.c || q.v < q.f;
      if (o) s += `<circle cx="${f1(X(i))}" cy="${f1(Y(q.v))}" r="${m ? 2.2 : 5}" fill="${P.bad}" stroke="${P.bg}" stroke-width="${m ? 0.5 : 1.5}"/>`;
      if (!m) {
        s += `<rect x="${f1(X(i) - 2)}" y="${t}" width="4" height="${H - t - b}" fill="transparent"${tip(`${dateText(q.d, d.p)} · ${pc(q.v)} · band ${pc(q.f)} to ${pc(q.c)}`)}/>`;
        if (i % Math.ceil(n / 5) === 0) s += T(X(i), H - 6, my(q.d), { c: P.mut, a: i ? 'middle' : 'start' });
      }
    });
    if (!m)
      s += [
        ['c', N.c],
        ['f', N.f],
        ['v', N.v],
      ]
        .map(([k, n2]) =>
          T(W - rr + 9, Y(d.z[k]) + 4, `${cut(n2, rr - 10 - tw(' ' + pc(d.z[k]), 11.5), 11.5)} ${pc(d.z[k])}`, {
            c: k === 'v' ? P.ink : P.ink2,
            w: k === 'v' ? 700 : 400,
            s: 11.5,
          }),
        )
        .join('');
    return s;
  },
};

/* Liquidity tanks */
D.tanks = {
  calc(rows, r) {
    const all = rows.length,
      q = [...rows]
        .sort((a, b) => (b[r.v] < b[r.l]) - (a[r.v] < a[r.l]))
        .slice(0, 8)
        .sort((a, b) => rows.indexOf(a) - rows.indexOf(b))
        .map((x) => ({ k: x[r.n], v: x[r.v] ?? 0, l: x[r.l] ?? 0 })),
      neg = q.find((x) => x.v < 0 || x.l < 0);
    if (neg) fail(`“${neg.k}” is below zero, and a tank can't be.`);
    const b = q.filter((x) => x.v < x.l),
      sp = sum(rows, r.v) - sum(rows, r.l),
      rest = sp < 0 ? `In all ${cr(-sp)} is missing` : `In all there is ${cr(sp)} to spare`;
    return {
      q,
      mx: Math.max(...q.map((x) => Math.max(x.v, x.l))),
      say: b.length ? `${b[0].k} is ${cr(b[0].l - b[0].v)} below its mark${b.length > 1 ? `, and ${b.length - 1} more` : ''}. ${rest}` : `Every tank is up to its mark. ${rest}`,
      sub: `The water is “${N[r.v]}”, the dashed line is “${N[r.l]}”. All tanks use one scale.${all > 8 ? ` 8 of ${all} are drawn, those below their mark first.` : ''}`,
    };
  },
  draw(d, W, H, P, m) {
    const n = d.q.length,
      cw = W / n,
      w = cw * 0.72,
      b = m ? 4 : 42,
      t = m ? 4 : 10,
      h = H - t - b,
      k = (h - (m ? 2 : 30)) / d.mx,
      rx = m ? 5 : 12;
    let s = '';
    d.q.forEach((q, i) => {
      const x = i * cw + (cw - w) / 2,
        base = t + h,
        y = base - q.v * k,
        low = q.v < q.l,
        c = low ? P.bad : P.s[0],
        g = gid(),
        a = Math.min(m ? 1.6 : 4, q.v * k * 0.2),
        wv = `M${f1(x)} ${f1(y)}Q${f1(x + w * 0.25)} ${f1(y - 2 * a)} ${f1(x + w / 2)} ${f1(y)}T${f1(x + w)} ${f1(y)}V${f1(base)}H${f1(x)}Z`;
      s += `<defs><clipPath id="${g}"><rect x="${f1(x)}" y="${t}" width="${f1(w)}" height="${f1(h)}" rx="${rx}"/></clipPath><linearGradient id="${g}l" x1="0" x2="0" y1="0" y2="1"><stop offset="0" stop-color="${c}" stop-opacity=".72"/><stop offset="1" stop-color="${c}"/></linearGradient></defs><rect x="${f1(x)}" y="${t}" width="${f1(w)}" height="${f1(h)}" rx="${rx}" fill="${P.land}"/><path d="${wv}" fill="url(#${g}l)" clip-path="url(#${g})"${tip(`${q.k} · holds ${cr(q.v)}, needs ${cr(q.l)}`)}/>`;
      const yl = base - q.l * k;
      s += `<path d="M${f1(x - (m ? 2 : 6))} ${f1(yl)}h${f1(w + (m ? 4 : 12))}" stroke="${P.ink}" stroke-width="${m ? 1.2 : 2}" stroke-dasharray="${m ? '3 2' : '6 4'}"/>`;
      if (!m) {
        const top = Math.min(y, yl);
        s +=
          T(x + w / 2, top - 11, num(q.v).replace('.0', ''), { c: low ? P.bad : P.ink, w: 800, s: 19, a: 'middle' }) +
          T(x + w / 2, base + 18, cut(q.k, cw, 12.5), { c: P.ink, w: 600, s: 12.5, a: 'middle' }) +
          T(x + w / 2, base + 34, low ? `${num(q.l - q.v)} short` : `${num(q.v - q.l)} to spare`, { c: low ? P.bad : P.mut, w: low ? 700 : 400, s: 11.5, a: 'middle' });
      }
    });
    return s;
  },
};

/* Horizon strips */
D.strips = {
  calc(rows, r) {
    const ds = [...new Set(rows.map((x) => x[r.d]))].sort();
    twoDates(ds);
    const every = [...by(rows, r.n)].map(([k, z]) => {
        const p = ds.map((d) =>
          sum(
            z.filter((x) => x[r.d] === d),
            r.v,
          ),
        );
        return { k, t: p.at(-1), z: p[0], p: p.map((v) => (v / p[0] - 1) * 100) };
      }),
      old = every.filter((x) => x.z > 0),
      away = every.length - old.length,
      q = old
        .sort((a, b) => b.t - a.t)
        .slice(0, 16)
        .sort((a, b) => b.p.at(-1) - a.p.at(-1));
    if (!q.length) fail(`No ${low(N[r.n])} has ${low(N[r.v])} on the first date, so nothing can be compared.`);
    const up = q.filter((x) => x.p.at(-1) > 0).length;
    return {
      q,
      ds,
      say: `${up} of ${q.length} are above where they started in ${my(ds[0])}`,
      sub: `Change in ${low(N[r.v])} since the first date. Red means below the start. Each darker layer is 10% more.${old.length > 16 ? ` The 16 largest of ${old.length} are drawn.` : ''}${away ? ` ${away} with nothing at the start left out.` : ''}`,
    };
  },
  draw(d, W, H, P, m) {
    const l = m ? 2 : 96,
      rr = m ? 2 : 58,
      b = m ? 2 : 22,
      n = d.q.length,
      h = (H - b) / n,
      g = m ? 1 : 2.5,
      X = (i) => l + (i / (d.ds.length - 1)) * (W - l - rr),
      B = 10;
    let s = '';
    d.q.forEach((q, j) => {
      const y = j * h,
        id = gid(),
        yb = y + h - g;
      s += `<clipPath id="${id}"><rect x="${l}" y="${f1(y)}" width="${f1(W - l - rr)}" height="${f1(h - g)}"/></clipPath><rect x="${l}" y="${f1(y)}" width="${f1(W - l - rr)}" height="${f1(h - g)}" fill="${P.land}" opacity=".55"/><g clip-path="url(#${id})">`;
      [1, -1].forEach((sn) => {
        for (let k = 0; k < 5; k++) {
          if (!q.p.some((v) => v * sn > k * B)) break;
          const c = mix(P.bg, sn > 0 ? P.s[0] : P.bad, [0.3, 0.52, 0.74, 0.9, 1][k]);
          const p = q.p.map((v, i) => [X(i), yb - Math.max(0, Math.min(1.0, (v * sn - k * B) / B)) * (h - g)]);
          s += `<path d="${mono(p)}L${f1(X(q.p.length - 1))} ${f1(yb)}L${l} ${f1(yb)}Z" fill="${c}"/>`;
        }
      });
      s += '</g>';
      if (!m) {
        const v = q.p.at(-1);
        s +=
          T(l - 10, y + h / 2 + 3, cut(q.k, l - 12, 12), { c: P.ink, w: 600, s: 12, a: 'end' }) +
          T(W - rr + 9, y + h / 2 + 3, grown(v), { c: v < 0 ? P.bad : P.ink2, w: 600, s: 12 }) +
          d.ds
            .map(
              (dd, i) =>
                `<rect x="${f1(X(i) - 8)}" y="${f1(y)}" width="16" height="${f1(h - g)}" fill="transparent"${tip(`${q.k} · ${my(dd)} · ${q.p[i] < 0 ? '−' : '+'}${Math.abs(q.p[i]).toFixed(1)}%`)}/>`,
            )
            .join('');
      }
    });
    const ev = Math.max(1, Math.round((d.ds.length - 1) / 4));
    if (!m)
      d.ds.forEach((q, i) => {
        if (i % ev === 0) s += T(X(i), H - 5, my(q), { c: P.mut, a: i ? (i === d.ds.length - 1 ? 'end' : 'middle') : 'start' });
      });
    return s;
  },
};

/* Us against the market */
D.market = {
  calc(rows, r) {
    const bad = rows.find((x) => [r.o, r.a, r.m, r.z].some((k) => x[k] == null) || x[r.a] > x[r.m] || x[r.m] > x[r.z]);
    if (bad) fail(`“${bad[r.n]}” has a blank, or its lowest, middle and highest are not in that order.`);
    if (rows.length > 20) fail(`There are ${rows.length} rows, too many to read. Filter the table to 20 or fewer.`);
    const q = rows.map((x) => ({ k: x[r.n], o: x[r.o], a: x[r.a], m: x[r.m], z: x[r.z], d: x[r.o] - x[r.m] })),
      hi = q.filter((x) => x.d > 0),
      w = q.reduce((m, x) => (x.d > m.d ? x : m));
    return {
      q,
      say: hi.length ? `${N[r.o]}: above the middle on ${hi.length} of ${q.length}, most on ${w.k}` : `${N[r.o]}: never above the middle`,
      sub: `The bar runs from “${N[r.a]}” to “${N[r.z]}”. The line is “${N[r.m]}”, the dot is “${N[r.o]}”.`,
    };
  },
  draw(d, W, H, P, m) {
    const l = m ? 4 : 122,
      rr = m ? 4 : 104,
      b = m ? 4 : 24,
      n = d.q.length,
      h = (H - b) / n,
      x0 = Math.min(...d.q.flatMap((q) => [q.a, q.o])) - 0.5,
      x1 = Math.max(...d.q.flatMap((q) => [q.z, q.o])) + 0.5,
      X = (v) => l + ((v - x0) / (x1 - x0)) * (W - l - rr),
      bh = Math.min(m ? 10 : 26, h * 0.5);
    let s = '';
    const sv = nice((x1 - x0) / 9);
    if (!m)
      for (let v = Math.ceil(x0 / sv) * sv; v <= x1; v += sv)
        s += `<path d="M${f1(X(v))} 0V${H - b}" stroke="${P.grid}"/>` + T(X(v), H - 6, +v.toFixed(2) + '%', { c: P.mut, a: 'middle' });
    d.q.forEach((q, i) => {
      const y = (i + 0.5) * h,
        g = gid(),
        c = q.d > 0 ? P.hi : P.s[0];
      s += `<defs><linearGradient id="${g}"><stop offset="0" stop-color="${P.soft}" stop-opacity=".45"/><stop offset="${f1(((q.m - q.a) / (q.z - q.a || 1)) * 100)}%" stop-color="${P.soft}"/><stop offset="1" stop-color="${P.soft}" stop-opacity=".45"/></linearGradient></defs><rect x="${f1(X(q.a))}" y="${f1(y - bh / 2)}" width="${f1(X(q.z) - X(q.a))}" height="${f1(bh)}" rx="${f1(bh / 2)}" fill="url(#${g})"${tip(`${q.k} · others ${pc(q.a)} to ${pc(q.z)}, middle ${pc(q.m)}`)}/><path d="M${f1(X(q.m))} ${f1(y)}H${f1(X(q.o))}" stroke="${c}" stroke-width="${m ? 2 : 4}"/><path d="M${f1(X(q.m))} ${f1(y - bh / 2 - 3)}v${f1(bh + 6)}" stroke="${P.ink}" stroke-width="${m ? 1.4 : 2.4}"/><circle cx="${f1(X(q.o))}" cy="${f1(y)}" r="${m ? 4 : 9}" fill="${c}" stroke="${P.bg}" stroke-width="${m ? 1 : 2.4}"${tip(`${q.k} · ${N.o} ${pc(q.o)}`)}/>`;
      if (!m)
        s +=
          T(0, y + 4, cut(q.k, l - 8, 12.5), { c: P.ink, w: 600, s: 12.5 }) +
          T(W, y - 1, pc(q.o), { c: P.ink, w: 700, s: 14, a: 'end' }) +
          T(W, y + 13, `${Math.abs(q.d).toFixed(2)} ${q.d > 0 ? 'above' : 'below'}`, { c: q.d > 0 ? P.hi : P.mut, s: 11, a: 'end', w: q.d > 0 ? 700 : 400 });
    });
    return s;
  },
};

// ---- what the app asks for ----
/* ---------- figures for the whole pages ---------- */
/** A figure: its name (`say`), its value and the line under it. */
const figure = (calc) => ({
  figure: true,
  calc: (rows, r) => {
    const [say, value, note] = calc(rows, r);
    return { say, value, note, sub: `${value}, ${note}` };
  },
  draw(d, W, H, P) {
    // `text-[24px] font-bold`, and `text-[11px] mt-1` under it
    let z = 24;
    while (z > 12 && width(d.value, z, true) > W) z--;
    const y = H / 2 + z * 0.35 - 8;
    return T(0, y, cut(d.value, W, z), { c: P.ink, s: z, w: 700 }) + T(0, y + 20, cut(d.note, W, 11), { c: P.mut, s: 11 });
  },
});
/** The rows of one side: the money going out (0) or coming in (1). */
const sideRows = (rows, r, i) => {
  const k = sidesOf(rows, r.side)[i];
  return [k, rows.filter((x) => x[r.side] === k)];
};
const amountOf = (i) => (rows, r) => {
  const [k, q] = sideRows(rows, r, i);
  return [k, cr(sum(q, r.v)), many(sum(q, '_r'), 'row').replace(/^\d+/, commas)];
};
const rateOf = (i) => (rows, r) => {
  const [k, q] = sideRows(rows, r, i);
  return [`${k}, ${low(N[r.r])}`, pc(wavg(q, r.r, r.v)), `weighted by ${low(N[r.v])}`];
};
D['f-dep'] = figure(amountOf(0));
D['f-loan'] = figure(amountOf(1));
D['f-cost'] = figure(rateOf(0));
D['f-yield'] = figure(rateOf(1));
D['f-spread'] = figure((rows, r) => {
  const [a, b] = [0, 1].map((i) => sideRows(rows, r, i)),
    gap = wavg(b[1], r.r, r.v) - wavg(a[1], r.r, r.v);
  return ['Spread', `${gap < 0 ? '−' : ''}${Math.abs(gap).toFixed(2)} points`, `${lowv(b[0])} less ${lowv(a[0])}`];
});
D['f-lcr'] = figure((rows, r) => {
  const { q } = D.limits.calc(rows, r),
    x = q.find((x) => /\blcr\b|liquidity cov/i.test(x.k)) ?? q.find((x) => x.k === rows[0][r.n]);
  return [x.k, fig(x.v, r.v), `limit ${fig(x.l, r.l)}, was ${fig(rows.find((y) => y[r.n] === x.k)[r.p], r.p)}`];
});
D['f-top'] = figure((rows, r) => {
  const d = D.packed.calc(rows, r);
  return [d.n === 1 ? 'The biggest name' : `The ${d.n} biggest names`, d.sh.toFixed(0) + '%', `of all ${low(N[r.v])}`];
});
D['f-days'] = figure((rows, r) => {
  const d = D.runway.calc(rows, r);
  return [`${N[r.v]} lasts`, d.n == null ? 'To the end' : many(d.n, d.un), d.w.k];
});
D['f-nii'] = figure((rows, r) => {
  const { q } = D.bridge.calc(rows, r);
  return [q.at(-1).k, cr(q.at(-1).v), `${sg(q.at(-1).v - q[0].v)}${unit()} on ${lowv(q[0].k)}`];
});

/** The designs that draw an amount as a size, and so can't show one below zero. */
const SIZES = {
  wall: 'v',
  clock: 'v',
  ridges: 'v',
  swarm: 'v',
  packed: 'v',
  map: 'v',
  flow: 'v',
  ledger: 'v',
  race: '',
  river: 'v',
  blocks: 'v',
  chord: 'v',
  stay: 'v',
  moves: 'v',
  hundred: 'v',
  corners: 'v',
  radar: 'v',
  tiles: 'v',
  payclock: 'v',
  bonds: 'v',
  rings: 'u',
  tanks: 'vl',
  'f-dep': 'v',
  'f-loan': 'v',
  'f-cost': 'v',
  'f-yield': 'v',
  'f-spread': 'v',
  'f-top': 'v',
};
/** Those that also draw below zero, but not a table of zeros. */
const MOVES = { runway: 'v', 'f-days': 'v', 'f-nii': 'v', calendar: 'v', bridge: 'v', race: 'v', shock: 'v', tree: 'vb', tide: 'i', strips: 'v' };
/** The values of the rows are fit to draw: none missing, none below zero where a size is drawn, and not all zero. */
const checked = (ask) => {
  const { id, rows, names } = ask;
  if (!rows.length && id !== 'share') fail('No rows are left to draw. Check the filter and the columns picked.');
  const keyed = Object.keys(names).find((k) => typeof rows[0]?.[k] === 'string');
  if (id !== 'shock')
    for (const k in names) {
      const gone = rows.find((x) => x[k] == null);
      if (gone) fail(`"${names[k]}" is blank${keyed && keyed !== k ? ` for “${gone[keyed]}”` : ' in some rows'}. Fill it in, or leave those rows out.`);
    }
  for (const k of MOVES[id] ?? '') if (!rows.some((x) => x[k])) fail(`"${names[k]}" is zero everywhere, so there is nothing to draw.`);
  for (const k of SIZES[id] ?? '') {
    const under = rows.find((x) => x[k] < 0);
    if (under) fail(`"${names[k]}" is below zero for “${keyed ? under[keyed] : 'some rows'}”. This design draws sizes, so every amount must be zero or more.`);
    if (!rows.some((x) => x[k] > 0)) fail(`"${names[k]}" is zero everywhere, so there is nothing to draw.`);
  }
};
const answer = (ask) => {
  const d = D[ask.id];
  if (!d) fail(`This version of the app has no design called "${ask.id}". Update the app.`);
  U = ask.unit;
  N = ask.names;
  PCT = ask.percent;
  uid = 0;
  checked(ask);
  const r = Object.fromEntries(Object.keys(ask.names).map((k) => [k, k])),
    data = d.calc(ask.rows, r, ask.more ?? {});
  if (ask.at) data.sub += ` ${ask.at}`;
  return { d, data };
};
const tried = (f) => {
  try {
    globalThis.__answer = JSON.stringify(f());
  } catch (e) {
    globalThis.__answer = JSON.stringify({ error: e && e.why ? e.why : `The design could not be drawn: ${(e && e.message) || e}` });
  }
};
/** The heading and the line under it. */
globalThis.designSay = (text) =>
  tried(() => {
    const { data } = answer(JSON.parse(text));
    return { say: data.say, sub: data.sub };
  });
/** The drawing, `w` by `h`; `mini` is the small picture of the gallery, without words. */
globalThis.designDraw = (text) =>
  tried(() => {
    const ask = JSON.parse(text);
    if (ask.icon) return { svg: chartIcon(ask), notes: [] };
    const { d, data } = answer(ask),
      // too small for words: the shapes alone, as in the gallery
      mini = ask.mini || (!d.figure && (ask.w < 250 || ask.h < 150)),
      body = d.draw(data, d.figure ? ask.w : Math.max(80, ask.w), d.figure ? ask.h : Math.max(50, ask.h), ask.look, mini);
    // a number that could not be worked out never reaches the page
    const shapes = body.replace(/>[^<]*</g, '><').replace(/ data-tip="[^"]*"/g, ''),
      odd = /NaN|undefined|Infinity/;
    if (odd.test(shapes) || (odd.test(body) && !odd.test(text))) fail('These columns do not fit this design: a number is missing. Pick other columns.');
    return { svg: `<svg width="${ask.w}" height="${ask.h}">${body}</svg>`, notes: [] };
  });

/* The small pictures of the plain charts in the gallery's list, 100 by 56. `a` is the accent colour, `b` the strong border. */
const icon = (n, a, b) => {
  const B = (l, h) =>
      l
        .map((v, i) => (h ? `<rect x="8" y="${6 + i * 11}" width="${v}" height="7" rx="1.5" fill="${a}"/>` : `<rect x="${10 + i * 16}" y="${50 - v}" width="11" height="${v}" rx="1.5" fill="${a}"/>`))
        .join(''),
    L = (d) => `<path d="${d}" fill="none" stroke="${a}" stroke-width="2.2"/>`,
    D = (l) => l.map(([x, y, r]) => `<circle cx="${x}" cy="${y}" r="${r || 3}" fill="${a}"/>`).join('');
  const m = {
    Bar: B([80, 62, 44, 30], 1),
    Column: B([42, 33, 25, 18, 12]),
    'Grouped bars': [0, 1, 2]
      .map(
        (i) => `<rect x="${12 + i * 28}" y="${14 + i * 7}" width="10" height="${36 - i * 7}" fill="${a}"/><rect x="${23 + i * 28}" y="${22 + i * 5}" width="10" height="${28 - i * 5}" fill="${b}"/>`,
      )
      .join(''),
    'Stacked column': [0, 1, 2, 3]
      .map((i) => `<rect x="${12 + i * 21}" y="${12 + i * 5}" width="14" height="16" fill="${b}"/><rect x="${12 + i * 21}" y="${29 + i * 5}" width="14" height="${21 - i * 5}" fill="${a}"/>`)
      .join(''),
    Bullet: [0, 1, 2]
      .map((i) => `<rect x="8" y="${8 + i * 15}" width="84" height="10" fill="${b}" opacity=".5"/><rect x="8" y="${11 + i * 15}" width="${66 - i * 14}" height="4" fill="${a}"/>`)
      .join(''),
    Pareto: B([42, 24, 14, 9, 5]) + `<path d="M15 12L31 6L47 4L63 3L79 2" fill="none" stroke="${b}" stroke-width="2"/>`,
    Lollipop: [70, 54, 38, 26].map((v, i) => `<path d="M8 ${9 + i * 12}h${v}" stroke="${b}" stroke-width="2"/><circle cx="${8 + v}" cy="${9 + i * 12}" r="4" fill="${a}"/>`).join(''),
    'Dot Plot': [
      [24, 70],
      [34, 60],
      [18, 44],
      [40, 82],
    ]
      .map(
        (v, i) =>
          `<path d="M${v[0]} ${9 + i * 12}H${v[1]}" stroke="${b}" stroke-width="2"/><circle cx="${v[0]}" cy="${9 + i * 12}" r="3.5" fill="${b}"/><circle cx="${v[1]}" cy="${9 + i * 12}" r="3.5" fill="${a}"/>`,
      )
      .join(''),
    Spine: [30, 24, 36, 18]
      .map((v, i) => `<rect x="${49 - v}" y="${5 + i * 12}" width="${v}" height="8" fill="${a}"/><rect x="51" y="${5 + i * 12}" width="${44 - v}" height="8" fill="${b}"/>`)
      .join(''),
    Line: L('M8 42L26 30L44 34L62 18L90 10') + D([[8, 42], [26, 30], [44, 34], [62, 18], [90, 10]]),
    'Line without markers': L('M8 42L20 34L30 37L40 26L52 30L62 18L74 21L92 8'),
    'Smoothed line': L('M8 42C18 42 20 24 32 24C44 24 46 38 58 38C74 38 74 10 92 10'),
    'Stepped line': L('M8 44H28V32H46V38H62V20H78V10H92'),
    'Smoothed area': `<path d="M8 50V42C18 42 20 24 32 24C44 24 46 34 58 34C74 34 74 10 92 10V50Z" fill="${a}" opacity=".45"/>` + L('M8 42C18 42 20 24 32 24C44 24 46 34 58 34C74 34 74 10 92 10'),
    'Stacked area': `<path d="M8 50V40L30 34L52 36L74 26L92 28V50Z" fill="${a}"/><path d="M8 38.5V26L30 20L52 18L74 8L92 6V26.5L74 24.5L52 34.5L30 32.5Z" fill="${b}"/>`,
    '100% stacked area': `<path d="M8 50V36L30 30L52 33L74 22L92 19V50Z" fill="${a}"/><path d="M8 6H92V17.5L74 20.5L52 31.5L30 28.5L8 34.5Z" fill="${b}"/>`,
    'Side-by-side bars': [0, 1, 2].map((i) => `<rect x="8" y="${5 + i * 16}" width="${80 - i * 20}" height="6.5" fill="${a}"/><rect x="8" y="${12.5 + i * 16}" width="${60 - i * 12}" height="6.5" fill="${b}"/>`).join(''),
    'Rounded columns': [36, 28, 42, 22, 16].map((v, i) => `<path d="M${10 + i * 16.5} 50V${56 - v}a6 6 0 0 1 12 0V50Z" fill="${a}"/>`).join(''),
    'Stacked bar': [84, 68, 52, 36].map((v, i) => `<rect x="8" y="${5 + i * 12}" width="${v * 0.6}" height="8" fill="${a}"/><rect x="${9.5 + v * 0.6}" y="${5 + i * 12}" width="${v * 0.4 - 1.5}" height="8" fill="${b}"/>`).join(''),
    '100% stacked bar': [56, 38, 62, 30].map((v, i) => `<rect x="8" y="${5 + i * 12}" width="${v}" height="8" fill="${a}"/><rect x="${9.5 + v}" y="${5 + i * 12}" width="${82.5 - v}" height="8" fill="${b}"/>`).join(''),
    Pie: `<circle cx="50" cy="28" r="23" fill="${b}"/><path d="M50 28V5A23 23 0 1 1 28.1 35.1Z" fill="${a}"/>`,
    'Half donut': `<path d="M24 45A26 26 0 0 1 76 45" fill="none" stroke="${b}" stroke-width="12"/><path d="M24 45A26 26 0 0 1 63 22.5" fill="none" stroke="${a}" stroke-width="12"/>`,
    Area: `<path d="M8 50V38L30 26L52 30L74 14L92 18V50Z" fill="${a}" opacity=".45"/>` + L('M8 38L30 26L52 30L74 14L92 18'),
    Combo: B([22, 30, 26, 34, 28]).replaceAll(a, b) + L('M15 22L31 14L47 18L63 8L79 12'),
    Candlestick: [0, 1, 2, 3, 4]
      .map((i) => `<path d="M${16 + i * 17} ${8 + (i % 3) * 6}v30" stroke="${b}"/><rect x="${12 + i * 17}" y="${15 + (i % 3) * 6}" width="8" height="14" fill="${i % 2 ? b : a}"/>`)
      .join(''),
    Bump: L('M8 14C40 14 40 42 92 42') + `<path d="M8 42C50 42 50 14 92 14M8 28H92" fill="none" stroke="${b}" stroke-width="2.2"/>`,
    'Surplus and Deficit': `<path d="M8 28Q28 -8 50 28Z" fill="${a}"/><path d="M50 28Q72 64 92 28Z" fill="${b}"/>`,
    'Fan Chart': `<path d="M52 26L92 4V40Z" fill="${a}" opacity=".3"/>` + L('M8 44L30 34L52 26L92 20'),
    Donut: `<circle cx="50" cy="28" r="17" fill="none" stroke="${b}" stroke-width="10"/><circle cx="50" cy="28" r="17" fill="none" stroke="${a}" stroke-width="10" stroke-dasharray="62 107"/>`,
    Treemap: `<rect x="8" y="5" width="44" height="46" fill="${a}"/><rect x="54" y="5" width="38" height="24" fill="${a}" opacity=".6"/><rect x="54" y="31" width="22" height="20" fill="${b}"/><rect x="78" y="31" width="14" height="20" fill="${b}" opacity=".6"/>`,
    Waterfall: `<rect x="8" y="22" width="13" height="28" fill="${a}"/><rect x="26" y="12" width="13" height="10" fill="${a}" opacity=".6"/><rect x="44" y="6" width="13" height="6" fill="${a}" opacity=".6"/><rect x="62" y="6" width="13" height="18" fill="${b}"/><rect x="80" y="24" width="13" height="26" fill="${a}"/>`,
    Sunburst: `<circle cx="50" cy="28" r="9" fill="${a}"/><circle cx="50" cy="28" r="15" fill="none" stroke="${b}" stroke-width="6" stroke-dasharray="40 4 24 4 18 4"/><circle cx="50" cy="28" r="23" fill="none" stroke="${a}" stroke-width="5" opacity=".6" stroke-dasharray="30 3 20 3 44 3"/>`,
    Funnel: [80, 58, 38, 20].map((v, i) => `<rect x="${50 - v / 2}" y="${5 + i * 12}" width="${v}" height="9" fill="${a}" opacity="${1 - i * 0.18}"/>`).join(''),
    Marimekko: `<rect x="8" y="5" width="36" height="26" fill="${a}"/><rect x="8" y="33" width="36" height="18" fill="${b}"/><rect x="46" y="5" width="26" height="16" fill="${a}"/><rect x="46" y="23" width="26" height="28" fill="${b}"/><rect x="74" y="5" width="18" height="32" fill="${a}"/><rect x="74" y="39" width="18" height="12" fill="${b}"/>`,
    Arc: [16, 24, 32]
      .map((r) =>
        [...Array(r / 2 - 2)]
          .map((_, i, q) => {
            const t = Math.PI * (1 + i / (q.length - 1));
            return `<circle cx="${50 + r * 1.2 * Math.cos(t)}" cy="${46 + r * 1.2 * Math.sin(t)}" r="2.6" fill="${i < q.length * 0.4 ? a : b}"/>`;
          })
          .join(''),
      )
      .join(''),
    Radar: `<path d="M50 5L74 22L65 50H35L26 22Z" fill="none" stroke="${b}" stroke-width="1.6"/><path d="M50 16L64 25L60 44H42L33 24Z" fill="${a}" opacity=".45"/><path d="M50 16L64 25L60 44H42L33 24Z" fill="none" stroke="${a}" stroke-width="2"/>`,
    Slope: [
      [12, 34],
      [24, 10],
      [36, 42],
      [46, 24],
    ]
      .map(
        (v, i) =>
          `<path d="M22 ${v[0]}L78 ${v[1]}" stroke="${i % 2 ? b : a}" stroke-width="2.2"/><circle cx="22" cy="${v[0]}" r="3" fill="${i % 2 ? b : a}"/><circle cx="78" cy="${v[1]}" r="3" fill="${i % 2 ? b : a}"/>`,
      )
      .join(''),
    'Small Multiples': [0, 1, 2, 3, 4, 5]
      .map((i) => {
        const x = 8 + (i % 3) * 29,
          y = 5 + Math.floor(i / 3) * 25;
        return `<rect x="${x}" y="${y}" width="26" height="21" rx="1.5" fill="${b}" opacity=".35"/><path d="M${x + 3} ${y + 14 - i}L${x + 9} ${y + 9 + i}L${x + 16} ${y + 12 - i}L${x + 23} ${y + 5 + (i % 3) * 3}" fill="none" stroke="${a}" stroke-width="1.8"/>`;
      })
      .join(''),
    '100% stacked': [30, 22, 35, 16]
      .map((v, i) => `<rect x="${12 + i * 21}" y="6" width="14" height="${v}" fill="${b}"/><rect x="${12 + i * 21}" y="${7 + v}" width="14" height="${43 - v}" fill="${a}"/>`)
      .join(''),
    'Sorted bar': [84, 66, 50, 37, 27, 18].map((v, i) => `<rect x="8" y="${4 + i * 8.4}" width="${v}" height="6" rx="1.2" fill="${a}"/>`).join(''),
    Calendar: [...Array(60)]
      .map((_, i) => `<rect x="${8 + Math.floor(i / 5) * 7.1}" y="${7 + (i % 5) * 8.8}" width="6" height="7.6" rx="1" fill="${a}" opacity="${0.12 + ((i * 13) % 17) / 20}"/>`)
      .join(''),
    Gantt: [
      [8, 34],
      [26, 30],
      [40, 38],
      [62, 30],
    ]
      .map((v, i) => `<rect x="${v[0]}" y="${6 + i * 12}" width="${v[1]}" height="8" rx="2" fill="${i % 2 ? b : a}"/>`)
      .join(''),
    Sankey: `<path d="M14 6C50 6 50 10 86 10V26C50 26 50 24 14 24Z" fill="${a}" opacity=".45"/><path d="M14 26C50 26 50 34 86 34V50C50 50 50 36 14 36Z" fill="${b}" opacity=".6"/><path d="M14 38C50 38 50 28 86 28V32C50 32 50 50 14 50Z" fill="${a}" opacity=".3"/><rect x="9" y="6" width="5" height="44" fill="${a}"/><rect x="86" y="10" width="5" height="22" fill="${a}"/><rect x="86" y="34" width="5" height="16" fill="${b}"/>`,
    Gauge: `<path d="M22 46A28 28 0 0 1 78 46" fill="none" stroke="${b}" stroke-width="9"/><path d="M22 46A28 28 0 0 1 64 21.8" fill="none" stroke="${a}" stroke-width="9"/><path d="M50 46L61 27" stroke="${a}" stroke-width="2.4"/><circle cx="50" cy="46" r="3.6" fill="${a}"/>`,
    Histogram: [8, 18, 32, 42, 30, 16, 7].map((v, i) => `<rect x="${10 + i * 11.5}" y="${50 - v}" width="10.5" height="${v}" fill="${a}"/>`).join(''),
    'Box plot': [0, 1, 2]
      .map((i) => `<path d="M${14 + i * 8} ${12 + i * 15}H${74 + i * 6}" stroke="${b}" stroke-width="2"/><rect x="${28 + i * 9}" y="${7 + i * 15}" width="26" height="10" fill="${a}"/>`)
      .join(''),
    Heatmap: [...Array(24)]
      .map((_, i) => `<rect x="${9 + (i % 6) * 14}" y="${4 + Math.floor(i / 6) * 12}" width="12.5" height="10.5" rx="1.5" fill="${a}" opacity="${0.15 + ((i * 7) % 11) / 13}"/>`)
      .join(''),
    'Dot Strip': D([...Array(18)].map((_, i) => [12 + ((i * 37) % 78), 11 + (i % 3) * 17])),
    Beeswarm: D([
      [50, 28],
      [42, 28],
      [58, 28],
      [46, 21],
      [54, 21],
      [46, 35],
      [54, 35],
      [34, 28],
      [66, 28],
      [62, 21],
      [24, 28],
      [78, 28],
      [50, 14],
    ]),
    Scatter: D([
      [14, 44],
      [24, 34],
      [33, 38],
      [42, 26],
      [54, 29],
      [60, 18],
      [72, 20],
      [84, 9],
    ]),
    Bubble: `<g opacity=".7">${D([
      [22, 36, 8],
      [44, 22, 13],
      [70, 34, 6],
      [82, 14, 9],
    ])}</g>`,
  };
  const map = () =>
    `<g transform="translate(20.8 0) scale(.05545)">${BD_MAP.map((x, i) => `<path d="${x[4]}" fill="${a}" opacity="${n === 'Flow Map' ? 0.2 : 0.2 + ((i * 7) % 10) / 13}"/>`).join('')}${n === 'Flow Map' ? `<path d="M560 330Q330 300 340 470Q420 640 650 700" fill="none" stroke="${a}" stroke-width="28"/>` : ''}</g>`;
  if (m[n]) return m[n];
  if (n === 'Flow Map' || n === 'Choropleth Map') return map();
  throw new Error(`no picture for ${n}`);
};

globalThis.chartIcon = (ask) => {
  const k = Math.min(ask.w / 100, ask.h / 56),
    x = (ask.w - 100 * k) / 2,
    y = (ask.h - 56 * k) / 2;
  return `<svg width="${ask.w}" height="${ask.h}"><g transform="translate(${x} ${y}) scale(${k})">${icon(ask.icon, ask.accent, ask.border)}</g></svg>`;
};

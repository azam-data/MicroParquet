// The app's side of the chart recipe engine. It runs inside QuickJS, which has no files, no network and no window, and answers two
// questions: `recipeInspect` (what does this recipe read, and is there something in it the app can't draw?) and `recipeDraw` (the
// drawing, as SVG text). A recipe is data: Vega's expressions are walked by vega-interpreter, never compiled into code.
"use strict";
(function () {
  const has = (o, k) => Object.prototype.hasOwnProperty.call(o, k);
  const isObj = v => v !== null && typeof v === "object" && !Array.isArray(v);
  const list = v => (v == null ? [] : Array.isArray(v) ? v : [v]);
  const clip = (s, n) => (s.length > n ? s.slice(0, n - 1) + "\u2026" : s);

  // no recipe text is ever turned into code
  delete globalThis.eval;
  const noCode = function () { throw new Error("A recipe can't run code."); };
  for (const f of [function () {}, async function () {}, function* () {}, async function* () {}]) {
    Object.defineProperty(Object.getPrototypeOf(f), "constructor", { value: noCode, writable: false, configurable: false });
  }
  globalThis.Function = noCode;

  // ------------------------------------------------------------------------------------------------ reading the text

  /** Deneb lets a recipe hold comments and trailing commas; JSON.parse does not. */
  function parseText(text) {
    let out = "", i = 0;
    const n = text.length;
    while (i < n) {
      const c = text[i];
      if (c === '"') {
        let j = i + 1;
        while (j < n && text[j] !== '"') j += text[j] === "\\" ? 2 : 1;
        out += text.slice(i, j + 1);
        i = j + 1;
      } else if (c === "/" && text[i + 1] === "/") {
        while (i < n && text[i] !== "\n") i++;
      } else if (c === "/" && text[i + 1] === "*") {
        const e = text.indexOf("*/", i + 2);
        i = e < 0 ? n : e + 2;
      } else if (c === "," && /^,(\s|\/\/[^\n]*\n|\/\*[\s\S]*?\*\/)*[\]}]/.test(text.slice(i, i + 400))) {
        i++;
      } else {
        out += c;
        i++;
      }
    }
    const spec = JSON.parse(out);
    if (!isObj(spec)) throw new Error("not an object");
    return spec;
  }

  function isLite(spec) {
    const s = String(spec.$schema || "");
    if (/\/vega-lite\//.test(s)) return true;
    if (/\/vega\//.test(s)) return false;
    const p = spec.usermeta && spec.usermeta.deneb && spec.usermeta.deneb.provider;
    if (p === "vegaLite") return true;
    if (p === "vega") return false;
    return !Array.isArray(spec.marks);
  }

  /** Every object in the recipe, with the keys that lead to it. The descriptions Deneb adds are not part of the drawing. */
  function walk(node, visit, path = []) {
    if (Array.isArray(node)) {
      node.forEach(v => walk(v, visit, path));
    } else if (isObj(node)) {
      visit(node, path);
      for (const k of Object.keys(node)) {
        if (k === "usermeta" || k === "values" || k === "datasets") continue;
        walk(node[k], visit, path.concat(k));
      }
    }
  }

  // ------------------------------------------------------------------------------------------------ the tables it reads

  const GENERATED = ["sequence", "graticule", "sphere"];
  const outside = d => has(d, "url");

  /** The recipe's data sources: `main` is the one the app's table takes the place of. */
  function sources(spec, lite) {
    const found = [];
    const add = (holder, key, data) => {
      if (!isObj(data) || GENERATED.some(g => has(data, g))) return;
      const id = JSON.stringify([data.url, data.values && data.name ? null : data.name, data.values]);
      const same = found.find(f => f.id === id);
      if (same) same.places.push([holder, key]);
      else found.push({ id, data, places: [[holder, key]] });
    };
    if (lite) {
      walk(spec, (o, path) => { if (has(o, "data") && !(path[path.length - 1] === "usermeta")) add(o, "data", o.data); });
    } else {
      list(spec.data).forEach((d, i, a) => { if (isObj(d) && !has(d, "source")) add(a, i, d); });
      walk(list(spec.marks), o => list(o.data).forEach((d, i, a) => { if (isObj(d) && outside(d)) add(a, i, d); }));
    }
    const rowsOf = d => {
      const v = has(d, "values") ? d.values : d.name && spec.datasets && spec.datasets[d.name];
      return Array.isArray(v) && isObj(v[0]) ? v : null;
    };
    const main =
      found.find(f => f.data.name === "dataset") ||
      found.find(f => outside(f.data) && !isShapes(f.data)) ||
      found.find(f => rowsOf(f.data)) ||
      found.find(f => f.data.name && !has(f.data, "values") && !(f.data.transform || []).length && !f.data.on) ||
      found.find(f => typeof f.data.values === "string");
    return { found, main, rows: main && rowsOf(main.data) };
  }

  const isShapes = d => (d.format && /topojson|geojson/.test(String(d.format.type))) || /\.(topojson|geojson)$|world-110m|us-10m/.test(String(d.url));

  // ------------------------------------------------------------------------------------------------ the fields it reads

  const EXPR_KEYS = ["calculate", "expr", "signal", "test", "update", "init"];
  // axis and legend expressions speak of a label, not of a row
  const GUIDES = ["axis", "axes", "legend", "legends", "header"];

  function exprFields(text) {
    const out = [];
    let ast;
    try { ast = vega.parseExpression(text); } catch (e) { return out; }
    ast.visit(node => {
      if (node.type !== "MemberExpression" || !node.object || !/^(datum|parent)$/.test(node.object.name || "")) return;
      const p = node.property;
      if (!node.computed && p.name) out.push(p.name);
      else if (node.computed && p.type === "Literal") out.push(String(p.value));
    });
    return out;
  }

  const plainName = f => f.replace(/\\(.)/g, "$1");
  const FIELD_LISTS = ["groupby", "fields", "fold", "flatten", "key", "lookup", "joinby", "id", "parentKey", "argmax", "argmin"];
  const LITE_OPS = ["density", "quantile", "regression", "loess", "on", "pivot", "impute", "stack", "field"];

  /** A name with a path in it, such as `argmax_Sales['Region']`: only a name in brackets can be a column, the rest is made by Vega. */
  const PATH = /^(\w+)\[(["'])(.+)\2\]$/;

  /** Calls `f(name, how)` for each place where the recipe names a field, and puts back what it returns. */
  function eachField(spec, lite, f) {
    const one = (o, k, how) => {
      const inner = typeof o[k] === "string" && PATH.exec(o[k]);
      if (inner) {
        const n = f(inner[3], how, o);
        if (n !== undefined) o[k] = inner[1] + "[" + JSON.stringify(n) + "]";
      } else if (typeof o[k] === "string") {
        const n = f(plainName(o[k]), how, o);
        if (n !== undefined) o[k] = n;
      } else if (Array.isArray(o[k])) {
        o[k].forEach((v, i) => {
          if (typeof v === "string") {
            const n = f(plainName(v), how, o);
            if (n !== undefined) o[k][i] = n;
          }
        });
      }
    };
    walk(spec, (o, path) => {
      const at = path[path.length - 1];
      const guide = path.some(p => GUIDES.includes(p));
      if (path.includes("usermeta") || at === "config") return;
      const step = lite ? path.includes("transform") : has(o, "type") && at === "transform";
      if (has(o, "field") && !guide) one(o, "field", { def: o, channel: path.includes("encoding") ? at : null, step });
      for (const k of FIELD_LISTS) if (has(o, k) && !(k === "key" && !step && lite) && !(k === "id" && !step) && !(k === "fields" && at === "select")) one(o, k, { step: true, list: k });
      if (step && lite) {
        for (const k of LITE_OPS) if (k !== "field" && has(o, k)) one(o, k, { step: true, number: !["pivot", "on"].includes(k) || k === "on", raw: ["density", "quantile", "regression", "loess"].includes(k) });
        if ((has(o, "pivot") || has(o, "impute")) && has(o, "value")) one(o, "value", { step: true, number: true });
      }
      if (lite && has(o, "repeat")) {
        if (Array.isArray(o.repeat)) one(o, "repeat", { repeat: true });
        else if (isObj(o.repeat)) for (const k of Object.keys(o.repeat)) one(o.repeat, k, { repeat: true });
      }
      if (!guide) {
        for (const k of EXPR_KEYS) if (typeof o[k] === "string") o[k] = exprEach(o[k], f);
        if (typeof o.filter === "string") o.filter = exprEach(o.filter, f);
        if (o.type === "filter" && typeof o.expr === "string") o.expr = exprEach(o.expr, f);
        // logical filters: { and: ["datum.x > 1", …] }
        for (const k of ["and", "or", "not"]) if (path.includes("filter") || has(o, "filter")) if (Array.isArray(o[k])) o[k].forEach((v, i) => { if (typeof v === "string") o[k][i] = exprEach(v, f); }); else if (typeof o[k] === "string") o[k] = exprEach(o[k], f);
      }
    });
  }

  function exprEach(text, f) {
    let out = text;
    for (const name of new Set(exprFields(text))) {
      const to = f(name, { expr: true }, null);
      if (to === undefined || to === name) continue;
      const q = name.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
      const put = (_, who) => who + "[" + JSON.stringify(to) + "]";
      out = out.replace(new RegExp("\\b(datum|parent)\\s*\\[\\s*(?:'" + q + "'|\"" + q + "\")\\s*\\]", "g"), put);
      if (/^[A-Za-z_$][\w$]*$/.test(name)) out = out.replace(new RegExp("\\b(datum|parent)\\.(?:" + q + ")(?![\\w$])", "g"), put);
    }
    return out;
  }

  // names a Vega transform gives its results when the recipe does not say otherwise
  const MADE = ["startAngle", "endAngle", "y0", "y1", "x0", "x1", "bin0", "bin1", "unit0", "unit1", "count", "x", "y", "r", "cx", "cy", "rx", "ry", "depth", "children", "path", "index", "vx", "vy", "fx", "fy", "data", "datum", "key", "value", "values", "density", "probability", "mark", "bounds", "parent", "source", "target", "text", "width", "height", "contour", "grid", "opacity", "label", "_vgsid_", "geojson", "type", "properties", "id", "angle", "font", "fontSize", "size", "stroke", "fill"];
  const RAW_OPS = ["mean", "average", "median", "count", "valid", "distinct", "stdev", "stdevp", "stderr", "variance", "variancep", "q1", "q3", "ci0", "ci1", "values"];

  /** What the recipe reads and what the app can't draw of it. */
  function inspect(text) {
    const spec = parseText(text);
    const lite = isLite(spec);
    const meta = isObj(spec.usermeta) ? spec.usermeta : {};
    const info = isObj(meta.information) ? meta.information : {};
    const out = {
      lite, name: words(info.name) || words(spec.name) || words(titleText(spec.title)), author: words(info.author), about: words(info.description) || words(spec.description),
      licence: words(meta.License || meta.license), picture: typeof info.previewImageBase64PNG === "string" ? info.previewImageBase64PNG : "", fields: [], rows: false, missing: [], own: [], still: false,
    };
    const missing = m => { if (!out.missing.includes(m)) out.missing.push(m); };
    const src = sources(spec, lite);
    if (!src.main) missing("a table: this recipe only draws numbers of its own");
    for (const f of src.found) {
      if (f === src.main || !outside(f.data)) continue;
      missing(isShapes(f.data) ? "map shapes from the internet (" + clip(String(f.data.url), 60) + ")" : "a second table (" + clip(String(f.data.url), 60) + ")");
    }
    // a second table inside the recipe: its fields would be mixed up with those of the app's table
    if (src.main) {
      const mine = new Set(src.rows ? Object.keys(src.rows[0]) : []);
      for (const f of src.found) {
        if (f === src.main || outside(f.data) || !(has(f.data, "values") || (f.data.name && spec.datasets && spec.datasets[f.data.name]))) continue;
        const own = has(f.data, "values") ? f.data.values : spec.datasets[f.data.name];
        if (!Array.isArray(own)) continue;
        if (lite) {
          let reads = false;
          for (const [view] of f.places) walk(view, o => { if (typeof o.field === "string") reads = true; });
          if (reads) missing("a second table of its own (" + own.length + " rows)");
        } else if (isObj(own[0]) && Object.keys(own[0]).some(k => mine.has(k))) {
          missing("a second table of its own ('" + (f.data.name || "") + "', " + own.length + " rows)");
        } else if (own.length && !Array.isArray(meta.dataset)) {
          out.own.push((f.data.name || "a list") + " (" + own.length + " rows)");
        }
      }
    }
    if (src.main && isShapes(src.main.data)) missing("map shapes from the internet (" + clip(String(src.main.data.url), 60) + ")");
    let drawn = 0;
    const raws = new Set();
    walk(spec, (o, path) => {
      const at = path[path.length - 1];
      if (path.includes("config")) return;
      const type = isObj(o.mark) ? o.mark.type : o.mark;
      if (typeof type === "string") {
        drawn++;
        if (type === "image") missing("pictures (image marks)");
        if (type === "boxplot" || type === "errorbar" || type === "errorband") out.rows = true;
        if (type === "point" || type === "circle" || type === "tick" || type === "square") {
          const e = o.encoding || {};
          if (isObj(e.x) && isObj(e.y) && [e.x, e.y].every(c => c.type === "quantitative" && c.field && !c.aggregate && !c.bin)) out.rows = true;
        }
      }
      if (!lite && at === "marks" && o.type === "image" && !(isObj(o.from) && usesHeatmap(o))) missing("pictures (image marks)");
      if (has(o, "type") && at === "transform") {
        if (o.type === "wordcloud") missing("word clouds");
        if (o.type === "heatmap") missing("smooth heat pictures (the heatmap transform)");
        if (["bin", "kde", "kde2d", "density", "quantile", "regression", "loess", "contour"].includes(o.type)) out.rows = true;
        if (o.type === "aggregate" && (!o.ops || o.ops.some(x => RAW_OPS.includes(x)) && !o.ops.every(x => x === "count" || x === "values" || x === "sum" || x === "max" || x === "min"))) out.rows = true;
      }
      if (lite) {
        if (RAW_OPS.includes(o.aggregate) || (RAW_OPS.includes(o.op) && path.includes("transform"))) out.rows = true;
        if (o.bin && path.includes("encoding")) out.rows = true;
        if (["density", "quantile", "regression", "loess"].some(k => has(o, k) && at === "transform")) out.rows = true;
      }
      if ((isObj(o.select) && /timer/.test(JSON.stringify([o.select.type, o.select.on]))) || o.select === "timer" || (isObj(o.events) && o.events.type === "timer") || (typeof o.events === "string" && /^timer/.test(o.events))) missing("animation");
      if ((has(o, "bind") && !["scales", "legend"].includes(o.bind)) || (has(o, "on") && at === "signals") || (lite && has(o, "select"))) out.still = true;
      if (at === "projection" && !out.map) out.map = true;
    });
    if (typeof meta.every_row === "boolean") out.rows = meta.every_row;
    out.fields = deneb(meta) || own(spec, lite, src);
    if (!out.fields.length && src.main) missing("a column: this recipe reads none");
    // a fault in the recipe itself is found now, not when the chart is drawn
    if (!out.missing.length) {
      const trial = structuredClone(spec);
      const errors = [];
      try {
        setMain(trial, lite, [], []);
        vega.parse(lite ? vegaLite.compile(trial, { logger: logger(errors) }).spec : sized(trial, 400, 300), {}, { ast: true });
      } catch (e) {
        errors.push(String(e.message || e));
      }
      if (errors.length) out.fault = clip(errors[0], 200);
    }
    return out;
  }

  const usesHeatmap = o => /datum\.image|"image"/.test(JSON.stringify(o.encode || {}));
  const words = v => (typeof v === "string" ? v.replace(/^["\s]+|["\s]+$/g, "") : "");
  const titleText = t => (typeof t === "string" ? t : isObj(t) ? list(t.text).filter(x => typeof x === "string").join(" ") : Array.isArray(t) ? t.join(" ") : "");

  /** The fields a Deneb template lists by itself. */
  function deneb(meta) {
    if (!Array.isArray(meta.dataset) || !meta.dataset.length) return null;
    return meta.dataset.filter(d => isObj(d) && typeof d.key === "string").map(d => {
      const type = d.type === "numeric" ? "number" : d.type === "dateTime" ? "date" : "any";
      return { key: d.key, label: words(d.name) || d.key, about: words(d.description), type, total: type === "number" || d.kind === "measure", optional: false };
    });
  }

  /** The fields found by reading the recipe. */
  function own(spec, lite, src) {
    const copy = structuredClone(spec);
    const uses = new Map();
    const made = new Set();
    const seen = src.rows ? new Set(src.rows.slice(0, 200).flatMap(r => Object.keys(r))) : null;
    walk(copy, (o, path) => {
      if (!path.includes("transform")) return;
      if (has(o, "as")) list(o.as).forEach(a => typeof a === "string" && made.add(a));
      if (has(o, "density")) ["value", "density"].forEach(a => made.add(a));
      if (has(o, "fold") || (has(o, "quantile") && lite)) ["key", "value", "prob"].forEach(a => made.add(a));
    });
    eachField(copy, lite, (name, how, holder) => {
      if (!uses.has(name)) uses.set(name, []);
      uses.get(name).push({ how, holder });
      return undefined;
    });
    const fields = [];
    for (const [name, all] of uses) {
      if (!name || name === "*") continue;
      if (seen ? !seen.has(name) : made.has(name) || (!lite && MADE.includes(name))) continue;
      const defs = all.map(u => u.how.def).filter(Boolean);
      const sample = seen ? src.rows.slice(0, 200).map(r => r[name]).find(v => v != null) : undefined;
      const type = t => defs.some(d => d.type === t);
      const grouped = type("nominal") || type("ordinal") || all.some(u => u.how.list === "groupby");
      const summed = all.some(u => u.how.number || (u.how.def && (u.how.def.aggregate && u.how.def.aggregate !== "count" && u.how.def.aggregate !== "distinct"))) || all.some(u => u.how.repeat && typeof sample === "number");
      let t = "any";
      if (type("temporal") || defs.some(d => d.timeUnit)) t = "date";
      else if (type("quantitative") || summed || (typeof sample === "number" && !grouped)) t = "number";
      fields.push({ key: name, label: name, about: "", type: t, total: t === "number", optional: !seen && all.every(u => u.how.expr || u.how.channel === "tooltip") });
    }
    return fields;
  }

  // ------------------------------------------------------------------------------------------------ the app's rows and names in it

  function setMain(spec, lite, rows) {
    const src = sources(spec, lite);
    if (!src.main) return null;
    if (lite) {
      for (const [o, k] of src.main.places) o[k] = { name: "__app_rows" };
      delete spec.datasets;
    } else {
      for (const [a, i] of src.main.places) {
        const d = a[i];
        delete d.url;
        delete d.format;
        d.values = rows;
      }
    }
    return src;
  }

  /** `{ field: column }` put in every place that names a field. A Deneb recipe has marks such as `__0__` for that. */
  function rename(spec, lite, map, isDeneb) {
    if (isDeneb) {
      const keys = Object.keys(map).sort((a, b) => b.length - a.length);
      const swap = v => {
        if (typeof v === "string") return keys.reduce((s, k) => (s.includes(k) ? s.split(k).join(map[k]) : s), v);
        if (Array.isArray(v)) return v.map(swap);
        if (isObj(v)) {
          const o = {};
          for (const k of Object.keys(v)) o[k === "usermeta" ? k : swap(k)] = k === "usermeta" ? null : swap(v[k]);
          return o;
        }
        return v;
      };
      return swap(spec);
    }
    eachField(spec, lite, name => (has(map, name) ? map[name] : undefined));
    return spec;
  }

  /** What belongs to the recipe's own table and would be wrong with another one: its titles, its axis ranges, its headline. */
  function tidy(spec, lite, names, isDeneb, notes) {
    delete spec.title;
    delete spec.usermeta;
    const wordsLeft = [], filters = [], fixed = [];
    walk(spec, (o, path) => {
      const at = path[path.length - 1];
      if (path.includes("config")) return;
      if (lite && path.includes("encoding") && !path.includes("scale") && typeof o.field === "string" && names.has(o.field)) {
        if (!isDeneb) {
          if (o.title) delete o.title;
          for (const g of ["axis", "legend", "header"]) if (isObj(o[g]) && o[g].title) delete o[g].title;
        }
        if (isObj(o.scale) && Array.isArray(o.scale.domain) && !o.scale.domain.some(isObj)) {
          if (o.scale.domain.some(v => typeof v === "number")) fixed.push(o.field);
          delete o.scale.domain;
        }
        for (const g of ["axis", "legend"]) if (isObj(o[g]) && Array.isArray(o[g].values)) delete o[g].values;
      }
      if (has(o, "filter") && at === "transform") filters.push(typeof o.filter === "string" ? o.filter : JSON.stringify(o.filter));
      if (o.type === "filter" && typeof o.expr === "string") filters.push(o.expr);
      if (lite && path.includes("encoding") && (typeof o.datum === "number" || typeof o.datum === "string") && !o.field) notes.push("The recipe has a fixed value of its own on its " + at + " axis: " + o.datum + ".");
      const t = titleText(has(o, "title") && !names.has(o.title) ? o.title : null);
      if (t) wordsLeft.push(t);
      if (isObj(o.mark) && typeof o.mark.text === "string") wordsLeft.push(o.mark.text);
      if (at === "text" && typeof o.value === "string" && /\p{L}{2}/u.test(o.value)) wordsLeft.push(o.value);
    });
    // a filter that names a value of the recipe's own table can leave nothing, or the wrong part, of this one
    for (const f of new Set(filters)) if ([...names].some(n => f.includes(n)) && /(["'][^"']*["']|[^\w"'.]\d)/.test(f.replace(/(datum|parent)\s*\[[^\]]*\]/g, "datum").replace(/(["'])([^"']*)\1/g, (w, _, n) => (names.has(n) ? "" : w)))) notes.push("The recipe keeps only the rows where " + clip(f, 120) + ".");
    if (fixed.length) notes.push("The recipe's own axis range is not used: the axis of " + [...new Set(fixed)].join(", ") + " fits your numbers.");
    const own = [...new Set(wordsLeft)].filter(w => !names.has(w));
    if (own.length && !isDeneb) notes.push("Words of the recipe itself, not of your table: " + own.slice(0, 4).map(w => "\u201c" + clip(w, 40) + "\u201d").join(", ") + (own.length > 4 ? " and " + (own.length - 4) + " more" : "") + ".");
  }

  function sized(spec, w, h) {
    const signals = list(spec.signals).map(s => s && s.name);
    let set = false;
    if (!has(spec, "width") && !signals.includes("width")) { spec.width = w; set = true; }
    if (!has(spec, "height") && !signals.includes("height")) { spec.height = h; set = true; }
    if (set && !has(spec, "autosize")) spec.autosize = { type: "fit", contains: "padding" };
    const text = JSON.stringify(spec);
    spec.signals = list(spec.signals);
    for (const [n, v] of [["pbiContainerWidth", w], ["pbiContainerHeight", h]]) if (text.includes(n) && !signals.includes(n)) spec.signals.unshift({ name: n, value: v });
    if (/\bpbiContainer\b/.test(text) && !signals.includes("pbiContainer")) spec.signals.unshift({ name: "pbiContainer", value: { width: w, height: h } });
    return spec;
  }

  function sizedLite(spec, w, h) {
    const multi = ["hconcat", "vconcat", "concat", "facet", "repeat"].some(k => has(spec, k));
    const e = spec.encoding || {};
    if (multi || e.row || e.column || e.facet) return spec;
    let set = false;
    const free = v => v === undefined || v === "container";
    if (free(spec.width)) { spec.width = w; set = true; }
    if (free(spec.height)) { spec.height = h; set = true; }
    if (set && !has(spec, "autosize")) spec.autosize = { type: "fit", contains: "padding" };
    return spec;
  }

  // ------------------------------------------------------------------------------------------------ the owner's rules for numbers

  // `audit` holds the columns that may not be added: rates, and balances of several dates. The recipe's own sums are watched as they
  // are made, on the very rows they are made of.
  let audit = null;
  const ADDS = ["sum", "product"], AVERAGES = ["mean", "average"];

  const roots = name => { const s = audit.from.get(name); return s ? [name, ...s] : [name]; };
  const fieldsOf = acc => (acc ? list(vega.accessorFields(acc)).flatMap(roots) : []);
  function derive(to, from) {
    if (!to || !from.length) return;
    if (!audit.from.has(to)) audit.from.set(to, new Set());
    from.forEach(f => f !== to && audit.from.get(to).add(f));
  }

  function check(op, acc, groupby, rows) {
    if (!acc || !rows || rows.length < 2) return;
    const from = fieldsOf(acc);
    const rate = from.find(f => audit.rates.has(f));
    const balance = from.find(f => audit.balances.has(f));
    const adds = ADDS.includes(op), averages = AVERAGES.includes(op);
    if (!(rate && (adds || averages)) && !(balance && adds)) return;
    const dates = Object.keys(rows[0]).filter(k => roots(k).some(r => audit.dates.has(r)));
    const groups = new Map();
    for (const t of rows) {
      const v = acc(t);
      if (v == null || v === "" || v !== v || (adds && +v === 0)) continue;
      const key = list(groupby).map(g => String(g(t))).join("\u0000");
      const g = groups.get(key);
      const day = dates.map(d => String(+t[d])).join("|");
      if (!g) { groups.set(key, { v: +v, day }); continue; }
      if (rate && (adds || +v !== g.v)) return refuse("rate", rate);
      if (balance && adds && day !== g.day) return refuse("balance", balance);
    }
  }
  function refuse(kind, name) {
    if (audit.problem) return;
    audit.problem = kind === "rate"
      ? "This recipe adds up or averages '" + name + "' over several rows, and a rate can't be added or averaged without its balance. Pick an amount for it, or match the recipe to columns that give one row for each mark."
      : "This recipe adds '" + name + "' of several dates together, and a balance of one date can't be added to that of another. Leave the date out, or filter the table to one date.";
  }

  function watch(name, before) {
    const T = vega.transforms[name];
    if (!T) return;
    const run = T.prototype.transform;
    T.prototype.transform = function (_, pulse) {
      if (audit) before(_, pulse.source && pulse.source.length ? pulse.source : pulse.add || []);
      return run.call(this, _, pulse);
    };
  }
  const results = (_, rows) => {
    const ops = _.ops || ["count"], fields = _.fields || [];
    ops.forEach((op, i) => {
      const f = fields[i];
      check(op, f, _.groupby, rows);
      if (f) derive((_.as && _.as[i]) || op + "_" + vega.accessorName(f), fieldsOf(f));
    });
  };
  watch("aggregate", results);
  watch("joinaggregate", results);
  watch("window", results);
  watch("pivot", (_, rows) => check(_.op || "sum", _.value, list(_.groupby).concat(_.field || []), rows));
  watch("stack", (_, rows) => { check("sum", _.field, _.groupby, rows); (_.as || ["y0", "y1"]).forEach(a => derive(a, fieldsOf(_.field))); });
  watch("pie", (_, rows) => check("sum", _.field, null, rows));
  for (const t of ["treemap", "pack", "partition"]) watch(t, (_, rows) => check("sum", _.field, null, rows.filter(r => !r.children)));
  watch("formula", _ => derive(_.as, fieldsOf(_.expr)));
  watch("timeunit", _ => (_.as || ["unit0", "unit1"]).forEach(a => derive(a, fieldsOf(_.field))));
  watch("bin", _ => (_.as || ["bin0", "bin1"]).forEach(a => derive(a, fieldsOf(_.field))));
  watch("fold", _ => derive((_.as || ["key", "value"])[1], list(_.fields).flatMap(fieldsOf)));

  // ------------------------------------------------------------------------------------------------ what Deneb adds to Vega

  let page = null;
  const shade = (hex, by) => {
    const c = [1, 3, 5].map(i => parseInt(hex.slice(i, i + 2), 16));
    return "#" + c.map(v => Math.round(by < 0 ? v * (1 + by) : v + (255 - v) * by).toString(16).padStart(2, "0")).join("");
  };
  const NAMED = { bad: "bad", negative: "bad", good: "good", positive: "good", neutral: "muted", min: "low", minimum: "low", middle: "muted", center: "muted", max: "brand", maximum: "brand" };
  vega.expressionFunction("pbiColor", (v, by) => {
    const t = page.theme;
    const c = typeof v === "number" || /^\d+$/.test(String(v)) ? t.palette[+v % t.palette.length] : t[NAMED[String(v).toLowerCase()]] || t.palette[0];
    return by ? shade(c, Math.max(-1, Math.min(1, +by))) : c;
  });
  vega.expressionFunction("pbiPatternSVG", (id, a) => a || page.theme.muted);
  vega.expressionFunction("containerSize", () => [page.w, page.h]);
  vega.expressionFunction("windowSize", () => [page.w, page.h]);
  vega.expressionFunction("screen", () => ({ width: page.w, height: page.h }));

  /** The number and date formats of Power BI that recipes use ("#,0.0", "0.0%", "#,0,,", "dd MMM yyyy"). Any other is refused. */
  function pbiFormat(value, format, options) {
    const o = isObj(format) ? format : isObj(options) ? options : {};
    const f = String(isObj(format) ? format.format || "" : format || "");
    if (value == null || value === "") return "";
    if (value instanceof Date || /[yMd]{2}/.test(f)) {
      const map = { yyyy: "%Y", yy: "%y", MMMM: "%B", MMM: "%b", MM: "%m", M: "%-m", dddd: "%A", ddd: "%a", dd: "%d", d: "%-d", HH: "%H", mm: "%M", ss: "%S" };
      return vega.defaultLocale().timeFormat((f || "dd MMM yyyy").replace(/yyyy|yy|MMMM|MMM|MM|M|dddd|ddd|dd|d|HH|mm|ss/g, m => map[m]))(new Date(value));
    }
    let v = +value;
    if (v !== v) return String(value);
    const parts = f.split(";");
    let p = parts[0];
    let sign = v < 0 ? "-" : "";
    if (v < 0 && parts[1]) { p = parts[1]; sign = ""; }
    if (v === 0 && parts[2]) p = parts[2];
    const m = /^((?:[^#0,.%\\"]|\\.|"[^"]*")*)([#0,]*)(?:\.([#0]+))?(,*)(%?)((?:[^#0,.%\\"]|\\.|"[^"]*")*)$/.exec(p);
    if (!m) throw new Error("the number format '" + clip(f, 30) + "'");
    const plain = s => s.replace(/\\(.)/g, "$1").replace(/"/g, "");
    if (!f) return vega.defaultLocale().format(",.2~f")(v);
    const head = m[2].replace(/,+$/, "");
    const thousands = (m[2].length - head.length) + m[4].length;
    v = Math.abs(v) / Math.pow(1000, thousands) * (m[5] ? 100 : 1);
    if (o.value) v /= +o.value >= 1e9 ? 1e9 : +o.value >= 1e6 ? 1e6 : +o.value >= 1e3 ? 1e3 : 1;
    const most = o.precision != null ? +o.precision : (m[3] || "").length, least = o.precision != null ? most : (m[3] || "").replace(/#/g, "").length;
    let s = v.toFixed(most);
    if (most > least) s = s.replace(new RegExp("0{1," + (most - least) + "}$"), "").replace(/\.$/, "");
    if (head.includes(",")) s = s.replace(/^\d+/, d => d.replace(/\B(?=(\d{3})+$)/g, ","));
    return sign + plain(m[1]) + s + m[5] + plain(m[6]);
  }
  vega.expressionFunction("pbiFormat", pbiFormat);

  // ------------------------------------------------------------------------------------------------ a small canvas

  // Vega's label placement looks at a picture of the marks to keep labels off them. This canvas holds only what is covered, not colours;
  // nothing drawn on it is shown.
  function canvas() {
    const c = { width: 1, height: 1, getContext: () => (c.ctx = c.ctx || context(c)) };
    return c;
  }
  function context(c) {
    let m = [1, 0, 0, 1, 0, 0], path = [], cur = null, cover = null, w = 0;
    const saved = [];
    const grid = () => { if (!cover || w !== c.width || cover.length !== c.width * c.height) { w = c.width; cover = new Uint8Array(w * c.height); } return cover; };
    const at = (x, y) => [m[0] * x + m[2] * y + m[4], m[1] * x + m[3] * y + m[5]];
    const line = (x, y) => { cur ? cur.push(at(x, y)) : g.moveTo(x, y); };
    const fill = rings => {
      const px = grid(), h = c.height;
      let top = h, end = 0;
      for (const r of rings) for (const p of r) { top = Math.min(top, p[1]); end = Math.max(end, p[1]); }
      for (let y = Math.max(0, Math.floor(top)); y < Math.min(h, Math.ceil(end)); y++) {
        const xs = [], ym = y + 0.5;
        for (const r of rings) for (let i = 0; i < r.length; i++) {
          const a = r[i], b = r[(i + 1) % r.length];
          if (a[1] <= ym !== b[1] <= ym) xs.push(a[0] + (ym - a[1]) / (b[1] - a[1]) * (b[0] - a[0]));
        }
        xs.sort((a, b) => a - b);
        for (let i = 0; i + 1 < xs.length; i += 2) px.fill(1, y * w + Math.max(0, Math.min(w, Math.floor(xs[i]))), y * w + Math.max(0, Math.min(w, Math.ceil(xs[i + 1]))));
      }
    };
    const g = {
      canvas: c, lineWidth: 1, globalAlpha: 1, fillStyle: "#000", strokeStyle: "#000", font: "",
      save() { saved.push(m.slice()); }, restore() { if (saved.length) m = saved.pop(); }, clip() {}, setLineDash() {}, fillText() {}, strokeText() {},
      setTransform(...a) { m = a; }, resetTransform() { m = [1, 0, 0, 1, 0, 0]; },
      translate(x, y) { [m[4], m[5]] = at(x, y); },
      scale(x, y) { m = [m[0] * x, m[1] * x, m[2] * y, m[3] * y, m[4], m[5]]; },
      rotate(a) { const s = Math.sin(a), k = Math.cos(a); m = [m[0] * k + m[2] * s, m[1] * k + m[3] * s, m[2] * k - m[0] * s, m[3] * k - m[1] * s, m[4], m[5]]; },
      beginPath() { path = []; cur = null; }, closePath() { if (cur && cur.length) { const a = cur[0]; cur.push(a.slice()); cur = [a.slice()]; path.push(cur); } },
      moveTo(x, y) { cur = [at(x, y)]; path.push(cur); }, lineTo: line,
      bezierCurveTo(a, b, d, e, x, y) { const p = g.last || [x, y]; for (let i = 1; i <= 8; i++) { const t = i / 8, u = 1 - t; line(u * u * u * p[0] + 3 * u * u * t * a + 3 * u * t * t * d + t * t * t * x, u * u * u * p[1] + 3 * u * u * t * b + 3 * u * t * t * e + t * t * t * y); } },
      quadraticCurveTo(a, b, x, y) { line(a, b); line(x, y); },
      arc(x, y, r, a0, a1, back) { let d = a1 - a0; if (back && d > 0) d -= 2 * Math.PI; if (!back && d < 0) d += 2 * Math.PI; for (let i = 0; i <= 24; i++) line(x + r * Math.cos(a0 + d * i / 24), y + r * Math.sin(a0 + d * i / 24)); },
      rect(x, y, a, b) { g.moveTo(x, y); line(x + a, y); line(x + a, y + b); line(x, y + b); g.closePath(); },
      fill() { fill(path); },
      stroke() {
        const r = Math.max(0.5, g.lineWidth / 2);
        for (const p of path) for (let i = 0; i + 1 < p.length; i++) {
          const [a, b] = [p[i], p[i + 1]], l = Math.hypot(b[0] - a[0], b[1] - a[1]) || 1, x = (b[1] - a[1]) / l * r, y = (a[0] - b[0]) / l * r;
          fill([[[a[0] + x, a[1] + y], [b[0] + x, b[1] + y], [b[0] - x, b[1] - y], [a[0] - x, a[1] - y]]]);
        }
      },
      fillRect(x, y, a, b) { fill([[at(x, y), at(x + a, y), at(x + a, y + b), at(x, y + b)]]); },
      clearRect() { cover = null; },
      measureText: s => ({ width: String(s).length * 6 }),
      createLinearGradient: () => ({ addColorStop() {} }), createRadialGradient: () => ({ addColorStop() {} }),
      getImageData(x, y, a, b) {
        const px = grid(), data = new Uint8ClampedArray(a * b * 4);
        for (let i = 0; i < b; i++) for (let j = 0; j < a; j++) if (px[(y + i) * w + x + j]) data[(i * a + j) * 4 + 3] = 255;
        return { data, width: a, height: b };
      },
    };
    // a curve starts where the path stands, in the path's own units
    for (const k of ["moveTo", "lineTo", "bezierCurveTo", "quadraticCurveTo"]) { const f = g[k]; g[k] = (...a) => { f(...a); g.last = a.slice(-2); }; }
    return g;
  }
  globalThis.document = { createElement: t => (t === "canvas" ? canvas() : null), querySelector: () => null, querySelectorAll: () => [] };

  // the same recipe and numbers always give the same drawing
  vega.setRandom(vega.randomLCG(7));

  // text is measured in the app's own font, so labels and margins fit
  const widths = new Map();
  vega.textMetrics.width = (item, text) => {
    const s = text == null ? "" : String(text);
    if (!s) return 0;
    const bold = item.fontWeight === "bold" || +item.fontWeight >= 600;
    const k = (bold ? "b" : "r") + s;
    let w = widths.get(k);
    if (w === undefined) {
      if (widths.size > 20000) widths.clear();
      widths.set(k, (w = __textWidth(s, bold)));
    }
    return w * (item.fontSize != null ? +item.fontSize || 0 : 11) / 100;
  };

  // ------------------------------------------------------------------------------------------------ the drawing

  function themeConfig(t) {
    const label = { fill: t.ink2, fontSize: 11 }, head = { fill: t.ink, fontSize: 11, fontWeight: 600 };
    return {
      background: null,
      axis: { labelColor: t.ink2, titleColor: t.ink, gridColor: t.grid, domainColor: t.baseline, tickColor: t.baseline, labelFontSize: 11, titleFontSize: 11, titleFontWeight: 600 },
      legend: { labelColor: t.ink2, titleColor: t.ink, labelFontSize: 11, titleFontSize: 11, titleFontWeight: 600 },
      header: { labelColor: t.ink2, titleColor: t.ink, labelFontSize: 11, titleFontSize: 11 },
      title: { color: t.ink, subtitleColor: t.ink2 },
      style: { "guide-label": label, "guide-title": head, "group-title": { fill: t.ink, fontSize: 13, fontWeight: 600 }, "group-subtitle": { fill: t.ink2, fontSize: 11 } },
      range: { category: t.palette, ramp: [t.low, t.brand], heatmap: [t.low, t.brand], ordinal: [t.low, t.brand] },
    };
  }
  const liteConfig = t => {
    const c = themeConfig(t);
    // the mark's own colour; the category range is for a colour channel
    return Object.assign(c, { mark: { color: t.palette[0], tooltip: true }, text: { color: t.ink }, rule: { color: t.ink2 }, view: { stroke: null }, tooltipFormat: { numberFormat: ",.2~f" } });
  };

  /** Every colour as rgb() or rgba(), so that the app needs no list of colour names. */
  function plainColours(svg) {
    const seen = new Map();
    return svg.replace(/ (fill|stroke|stop-color)="([^"]*)"/g, (all, key, v) => {
      if (v === "none" || v.startsWith("url(")) return all;
      if (!seen.has(v)) seen.set(v, vega.interpolate("rgb")(v, v)(0));
      return " " + key + '="' + seen.get(v) + '"';
    });
  }

  function logger(errors) {
    const o = { level() { return arguments.length ? o : 2; }, error(...a) { errors.push(a.map(String).join(" ")); return o; }, warn() { return o; }, info() { return o; }, debug() { return o; } };
    return o;
  }

  function tipText(v) {
    const one = x => (typeof x === "number" ? vega.defaultLocale().format(",.2~f")(x) : x instanceof Date ? vega.defaultLocale().timeFormat("%-d %b %Y")(x) : String(x));
    if (v == null || v === "") return "";
    if (isObj(v) && !(v instanceof Date)) return Object.keys(v).filter(k => !k.startsWith("_") && !isObj(v[k])).slice(0, 12).map(k => k + ": " + one(v[k])).join("\n");
    return one(v);
  }

  /** The marks as the pointer finds them, and how many there are. */
  function marksOf(view) {
    const tips = [];
    let drawn = 0, lost = 0, out = 0;
    const visit = (mark, dx, dy, seen) => {
      const data = !mark.role || mark.role === "mark" || /^scope/.test(mark.role) === false && !/^(axis|legend|title|frame|row|column|group)/.test(mark.role);
      const line = mark.marktype === "line" || mark.marktype === "area" || mark.marktype === "trail";
      for (const it of mark.items || []) {
        if (mark.marktype === "group") {
          const x = dx + (it.x || 0), y = dy + (it.y || 0);
          const room = mark.clip ? { x1: Math.max(seen.x1, x), y1: Math.max(seen.y1, y), x2: Math.min(seen.x2, x + (it.width || 0)), y2: Math.min(seen.y2, y + (it.height || 0)) } : seen;
          for (const m of it.items || []) visit(m, x, y, room);
          continue;
        }
        if (!data) continue;
        const b = it.bounds;
        const at = line ? { x1: it.x - 4, y1: it.y - 4, x2: it.x + 4, y2: it.y + 4 } : b;
        if (!at || !isFinite(at.x1 + at.x2 + at.y1 + at.y2) || at.x2 < at.x1) { if (it.defined !== false) lost++; continue; }
        if (line && it.defined === false) continue;
        if (it.opacity === 0) continue;
        drawn++;
        if (at.x2 + dx < seen.x1 - 1 || at.x1 + dx > seen.x2 + 1 || at.y2 + dy < seen.y1 - 1 || at.y1 + dy > seen.y2 + 1) { out++; continue; }
        const tip = tipText(it.tooltip);
        if (tip && tips.length < 4000) tips.push([at.x1 + dx, at.y1 + dy, at.x2 + dx, at.y2 + dy, tip]);
      }
    };
    const [ox, oy] = view.origin();
    visit(view.scenegraph().root, 0, 0, { x1: -ox, y1: -oy, x2: view._viewWidth - ox, y2: view._viewHeight - oy });
    return { tips, drawn, lost, out };
  }

  async function draw(req) {
    const isDeneb = req.deneb;
    let spec = parseText(req.text);
    const lite = isLite(spec);
    const notes = [], errors = [];
    page = { w: req.w, h: req.h, theme: req.theme };
    for (const n of ["pbiColorNominal", "pbiColorOrdinal"]) vega.scheme(n, req.theme.palette);
    vega.scheme("pbiColorLinear", [req.theme.low, req.theme.brand]);
    vega.scheme("pbiColorDivergent", [req.theme.bad, req.theme.grid, req.theme.good]);
    // Vega-Lite writes the names of an imputed field into expressions as they are, so they must be plain words
    const safe = n => (lite && /"impute"/.test(req.text) ? n.replace(/[^\p{L}\p{N}_]/gu, "_") : n);
    const names = req.names.map(safe);
    for (const k of Object.keys(req.map)) req.map[k] = safe(req.map[k]);
    const day = s => (s == null ? null : new Date(+s.slice(0, 4), +s.slice(5, 7) - 1, +s.slice(8, 10), +s.slice(11, 13), +s.slice(14, 16), +s.slice(17, 19)));
    const cols = req.columns.map((c, i) => (req.dates[i] ? c.map(day) : c));
    const rows = [];
    for (let r = 0; r < req.count; r++) {
      const o = {};
      for (let c = 0; c < names.length; c++) o[names[c]] = cols[c][r];
      // Deneb numbers its rows
      if (isDeneb) { o.__row__ = r; o.__selected__ = "neutral"; }
      rows.push(o);
    }
    spec = rename(spec, lite, req.map, isDeneb);
    tidy(spec, lite, new Set(names), isDeneb, notes);
    setMain(spec, lite, rows);
    let config = themeConfig(req.theme);
    if (lite) {
      spec = vegaLite.compile(sizedLite(spec, req.w, req.h), { logger: logger(errors), config: liteConfig(req.theme) }).spec;
      for (const d of list(spec.data)) if (d.name === "__app_rows") { d.values = rows; delete d.format; }
      config = {};
    } else {
      sized(spec, req.w, req.h);
    }
    audit = { rates: new Set(req.rates.map(safe)), balances: new Set(req.balances.map(safe)), dates: new Set(names.filter((_, i) => req.dates[i])), from: new Map(), problem: "" };
    try {
      const stop = what => { throw new Error("A recipe can't load anything" + (what ? " (" + clip(String(what), 60) + ")" : "") + "."); };
      const loader = { load: async u => stop(u), sanitize: async u => stop(u), http: async u => stop(u), file: async u => stop(u) };
      const view = new vega.View(vega.parse(spec, config, { ast: true }), { expr: vegaInterpreter.expressionInterpreter, renderer: "none", logger: logger(errors), loader });
      await view.runAsync();
      if (audit.problem) return { error: audit.problem };
      const svg = await view.toSVG();
      if (audit.problem) return { error: audit.problem };
      const m = marksOf(view);
      const bad = errors.filter(e => !/^Can not resolve event source/.test(e));
      if (bad.length) return { error: failed(bad[0].replace(/^Error: /, "")) };
      if (!m.drawn) return { error: "The recipe drew nothing with these columns. " + (notes.length ? notes.join(" ") : "Match its fields to other columns.") };
      if (m.out * 2 > m.drawn) return { error: "The recipe was written for numbers of another size: " + m.out + " of its " + m.drawn + " marks fall outside the chart. Pick other columns, or another recipe." };
      if (m.out) notes.push(m.out + " mark(s) fall outside the recipe's own axis range and are not shown.");
      if (m.lost) notes.push(m.lost + " mark(s) have no place on the chart (a blank or unusable value) and are left out.");
      return { svg: plainColours(svg), tips: m.tips, notes };
    } finally {
      audit = null;
    }
  }

  const answer = (p, set) => { globalThis.__answer = null; Promise.resolve().then(p).then(v => (globalThis.__answer = JSON.stringify(v)), e => (globalThis.__answer = JSON.stringify({ error: set(e) }))); };
  const why = e => String((e && e.message) || e);
  globalThis.recipeInspect = text => answer(() => inspect(text), e => (e instanceof SyntaxError || why(e) === "not an object" ? "This is not a chart recipe: the text is not valid JSON (" + clip(why(e), 120) + ")." : why(e)));
  // a slip inside the engine is a number or a word the recipe did not expect
  const failed = w => (/^((Type|Range)Error|node not found|Expected|Invalid|cannot read)/.test(w) ? "The recipe can't be drawn with these columns: something in them is not what it expects. Check what it says about each column, or pick others. (" + clip(w, 120) + ")" : "The recipe could not be drawn: " + clip(w, 200));
  globalThis.recipeDraw = text => answer(() => draw(JSON.parse(text)), e => failed(why(e)));
})();

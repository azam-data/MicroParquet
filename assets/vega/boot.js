// What Vega expects of its surroundings and QuickJS does not have. Nothing here reaches a file, the network or a clock that repeats.
"use strict";
globalThis.console = { log() {}, warn() {}, error() {}, info() {}, debug() {} };
globalThis.setTimeout = f => { Promise.resolve().then(() => f()); return 0; };
globalThis.clearTimeout = () => {};
globalThis.setInterval = () => 0;
globalThis.clearInterval = () => {};
globalThis.setImmediate = globalThis.setTimeout;
globalThis.structuredClone = function copy(v) {
  if (v === null || typeof v !== "object") return v;
  if (v instanceof Date) return new Date(+v);
  if (v instanceof RegExp) return new RegExp(v.source, v.flags);
  if (v instanceof Set) return new Set([...v].map(copy));
  if (v instanceof Map) return new Map([...v].map(([a, b]) => [copy(a), copy(b)]));
  if (Array.isArray(v)) return v.map(copy);
  const o = {};
  for (const k of Object.keys(v)) o[k] = copy(v[k]);
  return o;
};

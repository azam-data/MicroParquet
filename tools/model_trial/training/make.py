"""Makes the training examples: made-up tables, requests and right answers.

    python3 make.py <folder> [how many]

writes the tables to <folder>/worlds and the examples to <folder>/requests.jsonl. `model_trial lessons <folder>` then runs every
answer in the app, drops what does not run or does nothing, and writes the conversations the model learns from."""

import json
import pathlib
import random
import sys

import pages
import steps
import tables
from say import around, polite, reworded, typed

SEED, WORLDS = 20261229, 420
# the shares of the four kinds of request
KINDS = [("one", 38), ("several", 28), ("page", 24), ("ask", 10)]
CHAIN = "Several steps"
JOINS = [lambda p: ", then ".join(p), lambda p: ", ".join(p[:-1]) + " and " + p[-1], lambda p: ". Then ".join([p[0]] + p[1:]), lambda p: "; ".join(p), lambda p: "first " + p[0] + ", then " + " and ".join(p[1:]), lambda p: ", ".join(p[:-1]) + ", and after that " + p[-1], lambda p: ". ".join([p[0]] + [x[:1].upper() + x[1:] for x in p[1:]]), lambda p: " and ".join(p), lambda p: "\n".join(f"{i}. {x}" for i, x in enumerate(p, 1)), lambda p: " + ".join(p)]
# for two steps only: the second is said first
TURNED = [lambda p: f"{p[1]}, but first {p[0]}", lambda p: f"{p[1]}. Before that, {p[0]}"]


def weighted(rng, items):
    return rng.choices([i for i, _ in items], [w for _, w in items])[0]


def slip(rng, o, lines, names):
    """The same commands with one mistake a model makes, for it to learn how to read an error. The app must refuse them."""
    text = "\n".join(lines)
    if " / 100" in text and any(c.kind == "rate" and c.name in text for c in o.t.cols) and rng.random() < 0.8:
        return text.replace(" / 100", "", 1)
    cats = [c for c in o.t.cols if c.kind == "cat"]
    if lines[0].startswith("Table.Filter(") and rng.random() < 0.6:
        # the value looked for in another column, or its meaning written for its code
        used = [c for c in cats if f'column = {json.dumps(c.name)}, op = "' in lines[0]]
        if used and len(cats) > 1:
            c = used[0]
            code = next((v for v in c.values if v in c.meaning and f"value = {json.dumps(v)}" in lines[0]), None)
            if code and rng.random() < 0.5:
                return text.replace(f"value = {json.dumps(code)}", f"value = {json.dumps(c.meaning[code].capitalize())}", 1)
            other = rng.choice([x for x in cats if x is not c])
            return text.replace(f"column = {json.dumps(c.name)}", f"column = {json.dumps(other.name)}", 1)
    ways = [n for n in names if json.dumps(n) in text]
    if ways:
        n = rng.choice(ways)
        for other in (n.replace("_", " "), n.replace(" ", "_"), n.replace("_", ""), n + "s"):
            if other != n and other not in names:
                return text.replace(json.dumps(n), json.dumps(other), 1)
    return None


def one(rng, worlds, kind):
    w = rng.randrange(len(worlds))
    world = worlds[w]
    data = [t for t in world if t.shape == "data"]
    t = rng.choice(data)
    if kind in ("one", "several") and rng.random() < (0.3 if kind == "one" else 0.45):
        t = rng.choice([t for t in world if t.shape in ("messy", "wide")])
    o = steps.Open(rng, t)
    o.world = world
    names = o.names() + [v for c in t.cols for v in c.values]
    out = {"world": f"w{w:03}", "table": t.name, "before": "", "same": "", "how": "any", "answer": "", "question": "", "wrong": ""}
    if kind == "ask":
        ask, question = weighted(rng, pages.ASKS)(o)
        out.update(area=pages.ASK, ask=typed(rng, polite(rng, ask) if not ask.endswith("?") else ask, names), question=question)
        return out
    if kind == "page":
        p = weighted(rng, pages.PAGES)(o)
        lines, out["before"], new, how = p.lines, p.before, p.new, "any"
        ask = polite(rng, reworded(rng, rng.choice(p.orders))) if not p.asks or rng.random() < 0.7 else rng.choice(p.asks)
        out["area"] = p.area
    elif kind == "one":
        fn = weighted(rng, steps.SINGLE)
        p = fn(o)
        lines, new, how, out["area"] = p.lines, p.new, p.how, p.area
        out["same"] = p.same or ""
        ask = polite(rng, reworded(rng, rng.choice(p.orders))) if not p.asks or rng.random() < 0.65 else rng.choice(p.asks)
    else:
        parts, lines, new, how, used, head = [], [], [], "any", [], ""
        if rng.random() < 0.28:
            head, line = steps.scope(o)
            lines.append(line)
        for _ in range(rng.choice([1, 1, 2]) if head else rng.choice([2, 2, 2, 3, 3, 4])):
            fn = rng.choice([f for f in steps.CHAINED if f not in used])
            p = fn(o)
            used.append(fn)
            parts.append(reworded(rng, rng.choice([x for x in p.orders if ". " not in x and "?" not in x])))
            lines += p.lines
            new += p.new
            # the order asked for first is lost when a later step groups the rows
            how = "any" if p.area == steps.TOTALS and p.how == "any" else p.how if p.how != "any" else how
        out["area"] = CHAIN
        if head:
            ask = head + " and ".join(parts)
        elif len(parts) == 2 and rng.random() < 0.12:
            ask = rng.choice(TURNED)(parts)
        else:
            ask = polite(rng, rng.choice(JOINS)(parts))
    out.update(ask=typed(rng, ask, names + new), answer="\n".join(lines), how=how)
    out["ask"] = around(rng, out["ask"])
    if rng.random() < 0.11:
        out["wrong"] = slip(rng, o, lines, [c.name for c in t.cols]) or ""
    return out


def main():
    folder, count = pathlib.Path(sys.argv[1]), int(sys.argv[2]) if len(sys.argv) > 2 else 4000
    worlds = tables.make_worlds(SEED, WORLDS)
    for i, w in enumerate(worlds):
        tables.write(folder / "worlds" / f"w{i:03}", w)
        text = [c for t in w for c in getattr(t, "as_text", [])]
        (folder / "worlds" / f"w{i:03}" / "text_columns.json").write_text(json.dumps(text))
    rng, seen, made = random.Random(SEED + 1), set(), 0
    with open(folder / "requests.jsonl", "w", encoding="utf-8") as f:
        kind = weighted(rng, KINDS)
        while made < count:
            # a request that does not fit its table is drawn again with the same kind, so the shares hold
            try:
                x = one(rng, worlds, kind)
            except (steps.No, IndexError, StopIteration):
                continue
            if x["ask"].lower() in seen:
                continue
            seen.add(x["ask"].lower())
            f.write(json.dumps(x, ensure_ascii=False) + "\n")
            made += 1
            kind = weighted(rng, KINDS)
    print(f"{made} requests on {len(worlds)} made-up projects.")


main()

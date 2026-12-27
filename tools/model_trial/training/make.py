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
from say import polite, typed

SEED, WORLDS = 20261227, 96
# the shares of the four kinds of request
KINDS = [("one", 50), ("several", 13), ("page", 28), ("ask", 9)]
CHAIN = "Several steps"
JOINS = [lambda p: ", then ".join(p), lambda p: ", ".join(p[:-1]) + " and " + p[-1], lambda p: ". Then ".join([p[0]] + p[1:]), lambda p: "; ".join(p), lambda p: "first " + p[0] + ", then " + " and ".join(p[1:]), lambda p: ", ".join(p[:-1]) + ", and after that " + p[-1]]


def weighted(rng, items):
    return rng.choices([i for i, _ in items], [w for _, w in items])[0]


def slip(rng, o, lines, names):
    """The same commands with one mistake a model makes, for it to learn how to read an error. The app must refuse them."""
    text = "\n".join(lines)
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
        ask = polite(rng, rng.choice(p.orders)) if not p.asks or rng.random() < 0.7 else rng.choice(p.asks)
        out["area"] = p.area
    elif kind == "one":
        fn = weighted(rng, steps.SINGLE)
        p = fn(o)
        lines, new, how, out["area"] = p.lines, p.new, p.how, p.area
        out["same"] = p.same or ""
        ask = polite(rng, rng.choice(p.orders)) if not p.asks or rng.random() < 0.65 else rng.choice(p.asks)
    else:
        parts, lines, new, how, used = [], [], [], "any", []
        for _ in range(rng.choice([2, 2, 2, 3, 3, 4])):
            fn = rng.choice([f for f in steps.CHAINED if f not in used])
            p = fn(o)
            used.append(fn)
            parts.append(rng.choice([x for x in p.orders if ". " not in x and "?" not in x]))
            lines += p.lines
            new += p.new
            # the order asked for first is lost when a later step groups the rows
            how = "any" if p.area == steps.TOTALS and p.how == "any" else p.how if p.how != "any" else how
        out["area"] = CHAIN
        ask = polite(rng, rng.choice(JOINS)(parts))
    out.update(ask=typed(rng, ask, names + new), answer="\n".join(lines), how=how)
    if rng.random() < 0.09:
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

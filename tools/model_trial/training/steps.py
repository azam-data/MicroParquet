"""Requests about the rows and columns of the open table. Each function makes one step: how a person would ask for it, and the
commands that do it. Where the same thing can be done with a query, the query is given too, and the app has to get the same result
from both before the example is used."""

import datetime as dt
import re

import pool
from say import args, capital, cols, day, either, lit, lst, month_end, nice, number, plain, plural, q, rec, s
from tables import Col, styled

FILTER, COLUMNS, CLEAN, CALC, TOTALS, BANK = "Filter and sort", "Columns", "Cleaning", "New columns", "Totals and SQL", "Banking"


def reads_as(code, meaning):
    """Whether the letters of a code come in this order in its meaning: OPN in open."""
    left = iter(meaning.lower())
    return all(x in left for x in code.lower())


class No(Exception):
    """The step does not fit this table."""


class Step:
    def __init__(self, area, orders, lines, asks=(), same=None, how="any", new=()):
        self.area, self.orders, self.lines = area, list(orders), lines if isinstance(lines, list) else [lines]
        # asks: other ways to put it that stand alone; same: a query with the same result; new: names the request gives
        self.asks, self.same, self.how, self.new = list(asks), same, how, list(new)


class Open:
    """The open table as the steps so far have left it."""

    def __init__(self, rng, table):
        self.rng, self.t, self.cols, self.things = rng, table, [c for c in table.cols], plural(table.thing)
        self.plain_rows = True

    def pick(self, *kinds, but=()):
        found = [c for c in self.cols if c.kind in kinds and c.name not in but]
        if not found:
            raise No
        return self.rng.choice(found)

    def values(self, col):
        if col.name not in [c.name for c in self.t.cols]:
            raise No
        v = [x for x in self.t.data(col) if x != ""]
        return v

    def call(self, col, the=True):
        """The column as a person names it."""
        r = self.rng.random()
        if r < 0.55 or not col.say:
            return col.name
        word = self.rng.choice(col.say)
        return word if not the or word == col.name or col.kind == "period" else f"the {word}"

    def value(self, col, v):
        m = col.meaning.get(v)
        r = self.rng.random()
        if m and r < 0.5:
            return self.rng.choice([f"{m} ({v})", f"{v} ({m})"])
        # the meaning alone, where the code can be read off it
        if m and r < 0.75 and (v in pool.FLAGS or reads_as(v, m)):
            return m
        return v.lower() if not m and v[:1].isalpha() and not v.isupper() and self.rng.random() < 0.25 else v

    def name(self, *words):
        n = styled(self.rng.choice(words), self.rng.choices(["snake", "space", "camel"], [6, 2, 1])[0])
        if any(n.lower() == c.name.lower() for c in self.cols):
            raise No
        return n

    def names(self):
        return [c.name for c in self.cols]


MONEY = ("amount", "balance", "limit")
NUMBER = MONEY + ("count", "rate")


# ---- filters

def condition(o, kinds=("cat", "num", "date", "blank"), but=()):
    """One condition: (how it is said after "where", the record, the same in a query, the column)."""
    rng = o.rng
    kind = rng.choice(kinds)
    if kind == "cat":
        c = o.pick("cat", but=but)
        v = rng.choice(c.values)
        x = o.value(c, v)
        return rng.choice([f"{o.call(c)} is {x}", f"{o.call(c)} is {x}", f"{c.name} = {v}"]), rec(column=s(c.name), op=s("Equals"), value=s(v)), f"{q(c.name)} = {lit(v)}", c
    if kind == "num":
        c = o.pick(*NUMBER, but=but)
        v = sorted(float(x) for x in o.values(c))
        x = nice(v[int(len(v) * rng.uniform(0.25, 0.75))])
        pct = " percent" if c.kind == "rate" and rng.random() < 0.5 else ""
        n = number(rng, x, c.kind in MONEY) + pct
        op, sign, words = rng.choice([("Gt", ">", ["above", "more than", "over", "greater than"]), ("Lt", "<", ["below", "less than", "under"]), ("Gte", ">=", ["at least", "no less than"]), ("Lte", "<=", ["at most", "no more than", "up to"])])
        how = f"{n} or more" if op == "Gte" and rng.random() < 0.4 else f"{n} or less" if op == "Lte" and rng.random() < 0.4 else f"{rng.choice(words)} {n}"
        return f"{o.call(c)} is {how}", rec(column=s(c.name), op=s(op), value=s(plain(x))), f"{q(c.name)} {sign} {plain(x)}", c
    if kind == "date":
        c = o.pick("date", "due", but=but)
        v = sorted(dt.date.fromisoformat(x) for x in o.values(c))
        d = v[int(len(v) * rng.uniform(0.25, 0.75))]
        if rng.random() < 0.6:
            d = d.replace(day=1)
        op, sign, words = rng.choice([("Lt", "<", ["before", "earlier than"]), ("Gt", ">", ["after", "later than"]), ("Gte", ">=", ["on or after", "from", "not before"]), ("Lte", "<=", ["on or before", "no later than"])])
        return f"{o.call(c)} is {rng.choice(words)} {day(rng, d)}", rec(column=s(c.name), op=s(op), value=s(d.isoformat())), None, c
    c = rng.choice([c for c in o.cols if c.blanks and c.name not in but] or [None])
    if c is None:
        raise No
    empty = rng.random() < 0.5
    return f"{o.call(c)} is {'empty' if empty else 'filled in'}", rec(column=s(c.name), op=s("IsBlank" if empty else "IsNotBlank")), f"{q(c.name)} IS {'' if empty else 'NOT '}NULL", c


def where(sql):
    return None if sql is None else f'Table.Sql(Prev, {s("SELECT * FROM self WHERE " + sql)})'


def table_filter(records, more=""):
    return f"Table.Filter(Prev, {lst(records)}{more})"


def f_value(o):
    c = o.pick("cat")
    v = o.rng.choice(c.values)
    x, r, th = o.value(c, v), o.call(c), o.things
    return Step(FILTER, [f"keep only the {th} where {r} is {x}", f"show only the {x} {th}", f"filter {r} to {x}", f"keep just {x} in {c.name}", f"keep the {x} rows only"],
                table_filter([rec(column=s(c.name), op=s("Equals"), value=s(v))]),
                [f"only {x} {th}", f"I only want the {th} with {r} {x}", f"I just need {x}, nothing else in {c.name}", f"which {th} are {x}? show only those", f"{x} only"], where(f"{q(c.name)} = {lit(v)}"))


def f_not_value(o):
    c = o.pick("cat")
    v = o.rng.choice(c.values)
    x, r, th = o.value(c, v), o.call(c), o.things
    return Step(FILTER, [f"remove the {x} {th}", f"delete the rows where {r} is {x}", f"leave out {x} from {r}", f"drop all {x} rows", f"take out every {o.t.thing} with {r} {x}", f"exclude {x} {th}", f"get rid of {x} in {c.name}"],
                table_filter([rec(column=s(c.name), op=s("NotEquals"), value=s(v))]),
                [f"everything except {x}", f"I don't want the {x} {th} in here", f"all {th} but not the {x} ones", f"no {x} {th} please"], where(f"{q(c.name)} <> {lit(v)}"))


def f_list(o):
    c = o.pick("cat")
    if len(c.values) < 4:
        raise No
    vs = o.rng.sample(c.values, o.rng.choice([2, 2, 3]))
    out = o.rng.random() < 0.4
    x, r, th = [o.value(c, v) for v in vs], o.call(c), o.things
    if out:
        orders = [f"remove {either(x)}", f"leave out {either(x)} from {r}", f"delete the {th} where {r} is {either(x, 'or')}", f"exclude {either(x)}", f"drop both {x[0]} and {x[1]}" if len(x) == 2 else f"drop {either(x)}"]
        asks = [f"everything but {either(x)}", f"all {th} except those with {r} {either(x, 'or')}"]
    else:
        orders = [f"keep {either(x)} in {r}", f"show only the {either(x)} {th}", f"keep the {th} where {r} is {either(x, 'or')}", f"filter {r} to {either(x)}"]
        asks = [f"only {either(x)} please", f"I want {either(x)} and nothing else", f"{th} from {either(x, 'or')}"]
    sql = f"{q(c.name)} {'NOT ' if out else ''}IN ({', '.join(lit(v) for v in vs)})"
    return Step(FILTER, orders, table_filter([rec(column=s(c.name), op=s("NotInList" if out else "InList"), values=cols(vs))]), asks, where(sql))


def f_number(o):
    said, r, sql, c = condition(o, ("num",))
    th = o.things
    return Step(FILTER, [f"keep the {th} where {said}", f"show only rows where {said}", f"keep only {th} whose {said}" if not said.startswith("the ") else f"keep only {th} whose {said[4:]}"],
                table_filter([r]), [f"{th} where {said}", f"which {th} have {said.replace(' is ', ' ', 1)}? keep only those"], where(sql))


def f_out(o):
    """Rows taken out by a test that is not a plain value: what is blank stays."""
    said, r, sql, c = condition(o, ("num", "num", "date"))
    th = o.things
    return Step(FILTER, [f"delete the {th} where {said}", f"remove every row where {said}", f"take out the {th} where {said}", f"leave out rows if {said}"],
                table_filter([r], ", keep_matching = false"), [], where(f"NOT ({sql}) OR {q(c.name)} IS NULL") if sql else None)


def f_between(o):
    rng, c = o.rng, o.pick(*NUMBER)
    v = sorted(float(x) for x in o.values(c))
    a, b = nice(v[int(len(v) * rng.uniform(0.1, 0.4))]), nice(v[int(len(v) * rng.uniform(0.6, 0.9))])
    if a >= b:
        raise No
    x, y, r = number(rng, a, c.kind in MONEY), number(rng, b, c.kind in MONEY), o.call(c)
    return Step(FILTER, [f"keep the {o.things} with {r} between {x} and {y}", f"keep rows where {r} is from {x} to {y}", f"show only {r} between {x} and {y}, both included"],
                table_filter([rec(column=s(c.name), op=s("Between"), value=s(plain(a)), value2=s(plain(b)))]), [f"{o.things} with {r} from {x} up to {y}"], where(f"{q(c.name)} BETWEEN {plain(a)} AND {plain(b)}"))


def f_date(o):
    if o.rng.random() < 0.5:
        said, r, _, c = condition(o, ("date",))
        return Step(FILTER, [f"keep the {o.things} where {said}", f"show only rows where {said}"], table_filter([r]), [f"only the {o.things} where {said}", f"{o.things} where {said}"])
    rng, c = o.rng, o.pick("date", "due")
    d = dt.date.fromisoformat(rng.choice(o.values(c)))
    if rng.random() < 0.5:
        a, b, word = dt.date(d.year, 1, 1), dt.date(d.year, 12, 31), str(d.year)
        if all(x[:4] == word for x in o.values(c)):
            raise No
    else:
        a = d.replace(day=1)
        b, word = month_end(d.year, d.month), rng.choice([f"{d:%B} {d.year}", f"{d:%b} {d.year}"])
    r = o.call(c)
    return Step(FILTER, [f"keep the {o.things} with {r} in {word}", f"keep only {word} by {r}", f"show the rows where {r} falls in {word}"],
                table_filter([rec(column=s(c.name), op=s("Between"), value=s(a.isoformat()), value2=s(b.isoformat()))]), [f"{o.things} whose {c.name} is in {word}", f"only {word} please, going by {r}"])


def f_blank(o):
    said, r, sql, c = condition(o, ("blank",))
    x, th, empty = o.call(c), o.things, "IsBlank" in r
    if empty:
        orders = [f"keep only the {th} with no {c.name}", f"show the rows where {x} is empty", f"keep the {th} where {x} is missing"]
        asks = [f"which {th} have no {o.call(c, False)}? show only those", f"{th} without {o.call(c, False)}"]
    else:
        orders = [f"remove the rows where {x} is empty", f"keep only {th} that have {x}", f"drop the {th} with no {c.name}", f"delete rows with a blank {c.name}"]
        asks = [f"only {th} where {x} is filled in"]
    return Step(FILTER, orders, table_filter([r]), asks, where(sql))


def f_text(o):
    rng, c = o.rng, o.pick("cat", "name")
    words = [v for v in c.values if " " in v and v.replace(" ", "").isalpha()]
    if not words or c.meaning:
        raise No
    v = rng.choice(words).split()
    r = o.call(c)
    if rng.random() < 0.5:
        op, w, sql = "StartsWith", v[0], f"{q(c.name)} LIKE '{v[0]}%'"
        orders = [f"keep the rows where {r} starts with {w}", f"keep {o.things} whose {c.name} begins with {w}"]
    elif rng.random() < 0.6:
        op, w, sql = "Contains", v[-1], f"{q(c.name)} LIKE '%{v[-1]}%'"
        orders = [f"keep the rows where {r} contains {w}", f"keep {o.things} with the word {w} in {r}", f"show only {o.things} that have {w} in {c.name}"]
    else:
        op, w, sql = "EndsWith", v[-1], f"{q(c.name)} LIKE '%{v[-1]}'"
        orders = [f"keep the rows where {r} ends with {w}"]
    return Step(FILTER, orders, table_filter([rec(column=s(c.name), op=s(op), value=s(w))]), [], where(sql))


def f_two(o):
    a, ra, qa, ca = condition(o)
    b, rb, qb, cb = condition(o, but=(ca.name,))
    th = o.things
    sql = where(f"{qa} AND {qb}") if qa and qb else None
    return Step(FILTER, [f"keep the {th} where {a} and {b}", f"show only rows where {a} and also {b}", f"filter to {a} and {b}", f"keep {th} that meet both: {a}, {b}"],
                table_filter([ra, rb]), [f"{th} where {a} and {b}", f"which {th} have both {a} and {b}? show only those"], sql)


def f_or(o):
    a, ra, qa, ca = condition(o, ("cat", "num", "num"))
    b, rb, qb, cb = condition(o, ("cat", "num", "blank"), but=(ca.name,))
    th = o.things
    return Step(FILTER, [f"keep the {th} where {a} or {b}", f"show rows where either {a} or {b}", f"keep every {o.t.thing} that meets at least one of these: {a}, {b}"],
                table_filter([ra, rb], ', join = "Or"'), [f"{th} where {a}, or {b}, either one is enough"], where(f"{qa} OR {qb}"))


BIG = {"amount": ("biggest", "smallest"), "balance": ("largest", "smallest"), "limit": ("highest", "lowest"), "count": ("highest", "lowest"), "rate": ("highest", "lowest"), "date": ("newest", "oldest"), "due": ("latest", "earliest")}


def order_words(o, c, down):
    if c.kind in ("cat", "name", "id"):
        return o.rng.choice(["from Z to A", "Z to A"] if down else ["from A to Z", "alphabetically", "A to Z"])
    word = BIG[c.kind][0 if down else 1]
    more = {"date": ["newest first", "latest first"] if down else ["oldest first", "earliest first"], "due": ["latest first"] if down else ["earliest first", "soonest first"]}
    return o.rng.choice(more.get(c.kind) or ([f"{word} first", "from high to low", "descending", f"{word} on top"] if down else [f"{word} first", "from low to high", "ascending"]))


def level(c, down):
    return rec(column=s(c.name), descending=str(down).lower())


def f_sort(o):
    c, down = o.pick(*NUMBER, "date", "due", "cat", "name"), o.rng.random() < 0.6
    r, w = o.call(c), order_words(o, c, down)
    return Step(FILTER, [f"sort by {r}, {w}", f"sort the {o.things} by {r} {w}", f"order the rows by {r}, {w}", f"arrange by {r}, {w}"], f"Table.Sort(Prev, [{level(c, down)}])", [f"{r} {w}"] if c.kind in NUMBER else [], how="rows")


def f_sort2(o):
    a, b = o.pick("cat"), o.pick(*NUMBER, "date")
    x, y = o.rng.random() < 0.2, o.rng.random() < 0.7
    wa, wb = order_words(o, a, x), order_words(o, b, y)
    return Step(FILTER, [f"sort by {o.call(a)} {wa}, then by {o.call(b)} {wb}", f"sort by {a.name} ({wa}) and within each one by {o.call(b)}, {wb}", f"order by {o.call(a)} {wa}, and inside that {o.call(b)} {wb}"], f"Table.Sort(Prev, [{level(a, x)}, {level(b, y)}])", how="rows")


def f_top(o):
    rng, c, n, down = o.rng, o.pick(*NUMBER), o.rng.randint(3, 15), o.rng.random() < 0.7
    # without a tie at the cut, or more than one answer is right
    v = sorted((float(x) for x in o.values(c)), reverse=down)
    if not o.plain_rows or len(v) <= n or v[n - 1] == v[n] or len(set(v[:n])) < n:
        raise No
    big, r, th = BIG[c.kind][0 if down else 1], o.call(c, False), o.things
    return Step(FILTER, [f"keep the {n} {th} with the {big} {r}, {big} first", f"show the top {n} {th} by {r}" if down else f"show the bottom {n} {th} by {r}, {big} first", f"give me the {n} {big} by {r}, {big} first", f"sort by {r} {order_words(o, c, down)} and keep the first {n}"],
                [f"Table.Sort(Prev, [{level(c, down)}])", f'Table.KeepRows(Prev, "Top", 0, {n})'], [f"which {n} {th} have the {big} {r}? {big} first", f"{n} {big} {th} by {r}, {big} first"], how="rows")


def f_rows(o):
    rng, n = o.rng, o.rng.choice([5, 8, 10, 12, 15, 18])
    way = rng.choice(["Top", "Top", "Bottom", "Range"])
    if way == "Range":
        a = rng.randint(2, 9)
        return Step(FILTER, [f"keep rows {a} to {a + n - 1}", f"keep only row {a} up to row {a + n - 1}"], f'Table.KeepRows(Prev, "Range", {a}, {n})')
    w = "first" if way == "Top" else "last"
    return Step(FILTER, [f"keep the {w} {n} rows", f"show only the {w} {n} rows", f"cut the table to its {w} {n} rows"], f'Table.KeepRows(Prev, "{way}", 0, {n})', [f"just the {w} {n} rows"])


# ---- columns

def select(o, names):
    o.cols = [next(c for c in o.cols if c.name == n) for n in names]
    return f"Table.SelectColumns(Prev, {cols(names)})"


def c_keep(o):
    picked = o.rng.sample(o.cols, min(len(o.cols) - 1, o.rng.randint(2, 5)))
    said, exact = either([o.call(c, False) for c in picked]), either([c.name for c in picked])
    line = select(o, [c.name for c in picked])
    return Step(COLUMNS, [f"keep only the columns {exact}, in that order", f"show only {said}, in that order", f"cut the table down to {exact}, in this order"], line, [f"I only need {said}, in that order", f"just {exact} please, in that order"], how="cols")


def c_drop(o):
    if len(o.cols) < 4:
        raise No
    gone = o.rng.sample(o.cols, o.rng.choice([1, 1, 2, 2, 3]) if len(o.cols) > 5 else 1)
    said, exact = either([o.call(c) for c in gone]), either([c.name for c in gone])
    word = "column" if len(gone) == 1 else "columns"
    line = select(o, [c.name for c in o.cols if c not in gone])
    return Step(COLUMNS, [f"drop the {word} {exact}", f"remove {said} from the table", f"delete the {exact} {word}", f"take out {exact}", f"hide {exact} by removing the {word}"], line, [f"I don't need {said}", f"we can do without {exact}", f"all columns except {exact}"])


def c_move(o):
    if len(o.cols) < 3:
        raise No
    moved = o.rng.sample(o.cols, o.rng.choice([1, 1, 2]) if len(o.cols) > 4 else 1)
    rest = [c for c in o.cols if c not in moved]
    end = o.rng.random() < 0.35
    said = either([o.call(c) for c in moved])
    line = select(o, [c.name for c in (rest + moved if end else moved + rest)])
    orders = [f"move {said} to the end", f"put {said} last and keep the others as they are"] if end else [f"move {said} to the front", f"put {said} first and leave the rest as it is", f"make {said} the first column{'s' if len(moved) > 1 else ''}, the others stay in order"]
    return Step(COLUMNS, orders, line, how="cols")


NEW_NAMES = {"balance": ["Balance BDT", "Amount Due", "Position"], "amount": ["Amount BDT", "Figure", "Taka"], "rate": ["Rate Pct", "Pricing", "Rate"], "cat": ["Type", "Group Name", "Segment", "Category"], "date": ["Start", "Opened", "Entry Day"], "due": ["Ends On", "Expiry"], "id": ["Reference", "Number", "Code"], "name": ["Person", "Contact"], "count": ["Pieces", "Number Of"], "limit": ["Ceiling", "Approved Limit"]}


def rename(o, c, new):
    o.cols = [x.copy(new) if x is c else x for x in o.cols]
    return f"Table.RenameColumn(Prev, {s(c.name)}, {s(new)})"


def c_rename(o):
    c = o.pick(*NEW_NAMES)
    new, r = o.name(*NEW_NAMES[c.kind]), o.call(c)
    line = rename(o, c, new)
    return Step(COLUMNS, [f"rename {r} to {new}", f"call {r} {new} instead", f"change the name of {r} to {new}", f"give {c.name} the name {new}"], line, [f"{c.name} should be called {new}"], new=[new])


def c_rename2(o):
    a = o.pick(*NEW_NAMES)
    b = o.pick(*NEW_NAMES, but=(a.name,))
    x, y = o.name(*NEW_NAMES[a.kind]), o.name(*NEW_NAMES[b.kind])
    if x == y:
        raise No
    lines = [rename(o, a, x), rename(o, b, y)]
    return Step(COLUMNS, [f"rename {a.name} to {x} and {b.name} to {y}", f"call {a.name} {x} and {b.name} {y}", f"change two names: {a.name} becomes {x}, {b.name} becomes {y}"], lines, new=[x, y])


def c_copy(o):
    c = o.pick(*NUMBER, "cat", "date")
    new = o.name("Copy Of " + c.name.replace("_", " "), c.name.replace("_", " ") + " Orig", "Backup")
    o.cols = o.cols + [c.copy(new)]
    return Step(COLUMNS, [f"make a copy of {o.call(c)} called {new}", f"duplicate {c.name} as {new}", f"copy {c.name} into a new column {new}"], f"Table.DuplicateColumn(Prev, {s(c.name)}, {s(new)})", [f"I want {c.name} twice, the second one named {new}"], new=[new])


def c_index(o):
    new, a, by = o.name("Row No", "SL", "Line", "Seq"), o.rng.choice([1, 1, 1, 0, 10, 501]), o.rng.choice([1, 1, 1, 1, 10])
    more = f" in steps of {by}" if by > 1 else ""
    o.cols = o.cols + [Col(new, "index", [])]
    return Step(COLUMNS, [f"number the rows from {a}{more} in a new column {new}", f"add a row number column {new} starting at {a}{', going up by ' + str(by) if by > 1 else ''}", f"add a serial number called {new}, first row is {a}{more}", f"add a running number {new}, beginning with {a}{more}", f"count the rows in {new}, starting from {a}{more}"], f"Table.AddIndex(Prev, {s(new)}, {a}, {by})", new=[new])


def c_type(o):
    c = o.pick("count", "amount")
    to, words = o.rng.choice([("Text", ["text"]), ("Decimal", ["a decimal number", "decimals"]) if c.kind == "count" else ("Text", ["text"])])
    o.cols = [x if x is not c else Col(c.name, "text", c.say) for x in o.cols]
    w = o.rng.choice(words)
    return Step(COLUMNS, [f"change {o.call(c)} to {w}", f"make {c.name} {w}", f"store {c.name} as {w}"], f"Table.ChangeType(Prev, {cols([c.name])}, {s(to)})")


def c_unpivot(o):
    if o.t.shape != "wide" or len(o.cols) != len(o.t.cols) or any(a is not b for a, b in zip(o.cols, o.t.cols)):
        raise No
    keep, heads, p = o.cols[0], o.cols[1:], o.t.period
    o.cols = [keep, Col("Attribute", "cat", [p], [h.name for h in heads]), Col("Value", "count", [])]
    return Step(COLUMNS, [f"turn the {p} columns into rows", f"unpivot the {plural(p)}, keep {keep.name}", f"make one row for each {keep.name} and {p}", f"stack {either([h.name for h in heads])} into rows next to {keep.name}"], f"Table.Unpivot(Prev, {cols([keep.name])}, true)", [f"I want {keep.name}, Attribute and Value instead of a column per {p}"], how="any")


# ---- cleaning

def round_word(n):
    return "whole numbers" if n == 0 else f"{n} decimal{'s' if n > 1 else ''}"


def k_round(o):
    c, n = o.pick("amount", "balance", "rate", "new"), o.rng.choice([0, 0, 1, 1, 2])
    how = o.rng.choice(["Round", "Round", "Round", "RoundUp", "RoundDown"])
    r = o.call(c)
    if how == "Round":
        orders = [f"round {r} to {round_word(n)}", f"show {r} with {round_word(n)}, rounded", f"round off {r} to {round_word(n)}"]
    elif how == "RoundUp":
        orders = [f"round {r} up to {round_word(n)}", f"always round {r} upwards, to {round_word(n)}"]
    else:
        orders = [f"round {r} down to {round_word(n)}", f"cut {r} to {round_word(n)}, never rounding up"]
    return Step(CLEAN, orders, f"Table.{how}(Prev, {s(c.name)}, {n})")


def k_upper(o):
    c = o.pick("name", "spaced", "cat", "group")
    up, r = o.rng.random() < 0.6, o.call(c)
    if up:
        orders = [f"put {r} in capital letters", f"make {r} upper case", f"write {r} in capitals", f"change {c.name} to all caps"]
    else:
        orders = [f"make {r} lower case", f"put {r} in small letters", f"change {c.name} to lowercase"]
    o.cols = [x if x is not c else Col(c.name, "text", c.say) for x in o.cols]
    return Step(CLEAN, orders, f"Text.{'Upper' if up else 'Lower'}(Prev, {cols([c.name])})")


def k_distinct(o):
    c = o.pick("cat")
    r = o.call(c)
    o.plain_rows = False
    return Step(CLEAN, [f"keep one row for each {o.call(c, False)}, the first one", f"keep only the first {o.t.thing} of every {o.call(c, False)}", f"remove repeats of {r} so each appears once, keeping the first"], f"Table.Distinct(Prev, {cols([c.name])})")


def messy(o, kind):
    if o.t.shape != "messy":
        raise No
    return o.pick(kind)


def k_trim(o):
    c = messy(o, "spaced")
    r = o.call(c)
    return Step(CLEAN, [f"trim {r}", f"remove the extra spaces in {r}", f"clean the spaces in {c.name}", f"get rid of the double and leading spaces in {c.name}"], f"Table.Trim(Prev, {cols([c.name])})", [f"{r} has too many spaces, fix that", f"there are stray blanks in {c.name}, clean them up"])


def k_fill(o):
    c = messy(o, "group")
    o.cols = [x if x is not c else Col(c.name, "filled", c.say, c.values) for x in o.cols]
    return Step(CLEAN, [f"fill down {o.call(c)}", f"fill the empty {c.name} cells with the value above", f"copy {o.call(c)} down into the blanks", f"repeat {c.name} on every row, taking it from the row above"], f"Table.FillDown(Prev, {s(c.name)})", [f"{c.name} is only written on the first line of each block, fill in the rest"])


def k_number(o):
    c = messy(o, "numtext")
    o.cols = [x if x is not c else Col(c.name, "new", c.say) for x in o.cols]
    return Step(CLEAN, [f"turn {o.call(c)} into numbers", f"convert {c.name} from text to a number", f"make {c.name} a number", f"read {c.name} as a number"], f"Table.ToNumber(Prev, {cols([c.name])})", [f"{c.name} is text but should be a number", f"I can't add up {c.name} because it is text, fix it"])


def k_date(o):
    c, order = messy(o, "datetext"), o.t.order
    how = {"Dmy": ["day/month/year", "day first", "DD/MM/YYYY", "D/M/Y"], "Mdy": ["month/day/year", "month first", "MM/DD/YYYY"], "Iso": ["year-month-day", "YYYY-MM-DD"]}[order]
    w = o.rng.choice(how)
    o.cols = [x if x is not c else Col(c.name, "newdate", c.say) for x in o.cols]
    return Step(CLEAN, [f"turn {o.call(c)} into dates, it is written {w}", f"read {c.name} as a date ({w})", f"convert {c.name} to a date, {w}", f"make {c.name} a real date, the format is {w}"], f"Table.SetToDate(Prev, {cols([c.name])}, {s(order)})", [f"{c.name} is text, it should be a date. It is {w}"])


def k_split(o):
    c = messy(o, "code")
    sep, n = o.t.sep, o.t.parts
    word = {"-": "dash", "/": "slash", "|": "bar |", ".": "dot", "_": "underscore"}[sep]
    o.cols = [x for x in o.cols if x is not c] + [Col("?", "none", [])]
    return Step(CLEAN, [f"split {o.call(c)} at the {word} into {n} columns", f"break {c.name} into its {n} parts, they are separated by {sep}", f"separate {c.name} on \"{sep}\" into {n} columns"], f"Table.SplitColumn(Prev, {s(c.name)}, {s(sep)}, {n})", [f"{c.name} holds {n} things joined by a {word}, I want them in {n} columns"])


def k_repeat(o):
    if o.t.shape != "messy":
        raise No
    o.plain_rows = False
    return Step(CLEAN, ["remove duplicate rows", "delete the repeated lines", "keep each identical row only once", "take out exact duplicates"], "Table.Distinct(Prev, [])", ["there are duplicate rows, clean them out", "the same line comes up more than once, I want it once"])


def k_names(o):
    c = messy(o, "spaced")
    new = o.name(c.name.replace("_", " ") + " Std", "Name Clean", "Standard Name")
    o.cols = o.cols + [Col(new, "text", [])]
    return Step(CLEAN, [f"add a column {new} with {o.call(c)} written one way, using the app's name cleaning", f"standardise the names in {c.name} into a new column {new}", f"normalise {c.name} into {new}", f"put the cleaned spelling of {o.call(c)} in {new}, with the app's own name cleaning", f"add {new}: {c.name} with every name spelt one way, by the app's cleaning"], f"Text.NormaliseNames(Prev, {s(c.name)}, {s(new)})", new=[new])


# ---- new columns

def added(o, new, formula, orders, asks=(), kind="new", area=CALC):
    o.cols = o.cols + [Col(new, kind, [])]
    return Step(area, orders, f"Table.AddColumn(Prev, {s(new)}, {s(formula)})", asks, new=[new])


def n_unit(o):
    c = o.pick("amount", "balance", "limit")
    word, short, size = o.rng.choice([("crore", "Cr", 10_000_000), ("lakh", "Lac", 100_000), ("million", "Mn", 1_000_000), ("thousand", "K", 1_000)])
    new, r = o.name(c.name.replace("_", " ") + " " + short, "In " + word.capitalize()), o.call(c)
    tell = o.rng.choice([f" (1 {word} = {size:,})", "", ""])
    return added(o, new, f"{q(c.name)} / {size}", [f"add {new}, {r} in {plural(word) if word == 'thousand' else word}{tell}", f"show {r} in {word}{tell} in a new column {new}", f"add a column {new} with {c.name} divided by {size:,}"], [f"I want {r} in {word} too, as {new}"])


PAIRS = [("Revenue", "Cost", ["Profit", "Gross Profit"], "profit"), ("Credit Limit", "Loan Balance", ["Free Limit", "Room"], "unused limit"), ("Card Limit", "Card Balance", ["Open To Buy", "Free Limit"], "free limit"), ("Approved Cost", "Spent", ["Left To Spend", "Remaining"], "money left"), ("Bill Amount", "Collected", ["Unpaid", "Still Due"], "unpaid part"), ("Debit", "Credit", ["Net Entry", "Net"], "net amount"), ("Basic Pay", "Deduction", ["Net Basic", "Take Home"], "pay after deductions"), ("Revenue", "Discount", ["Net Revenue", "After Discount"], "revenue after discount"), ("On Hand", "Reorder Level", ["Above Reorder", "Spare"], "stock above the reorder level"), ("BDT Amount", "Fee", ["Net Taka", "Paid Out"], "amount after the fee")]
SUMS = [("Basic Pay", "Allowance", ["Gross Pay", "Total Pay"], "gross pay"), ("Net Amount", "Tax", ["Gross Amount", "Invoice Total"], "amount with tax"), ("Loan Balance", "Past Due", ["Exposure", "All Owed"], "everything owed")]
SHARES = [("Revenue", "Quantity", ["Price Each", "Revenue Per Piece"], "revenue per piece", 1), ("Bill Amount", "Units Used", ["Cost Per Unit", "Unit Price"], "bill per unit", 1), ("BDT Amount", "USD Amount", ["FX Rate", "Taka Per Dollar"], "taka per dollar", 1), ("Loan Balance", "Credit Limit", ["Usage Pct", "Used Pct"], "share of the limit in use", 100), ("Card Balance", "Card Limit", ["Usage Pct", "Used Pct"], "share of the card limit used", 100), ("Spent", "Approved Cost", ["Spent Pct", "Budget Used"], "share of the approved cost already spent", 100), ("Collected", "Bill Amount", ["Collection Pct", "Paid Pct"], "part of the bill collected", 100), ("Discount", "Revenue", ["Discount Pct"], "discount against revenue", 100), ("Tax", "Net Amount", ["Tax Pct"], "tax against the net amount", 100), ("Stock Value", "On Hand", ["Value Each"], "value per piece", 1), ("Past Due", "Loan Balance", ["Past Due Pct"], "past due against the loan balance", 100)]


PAIRS, SUMS, SHARES = PAIRS + pool.PAIRS, SUMS + pool.SUMS, SHARES + pool.SHARES
CLEAR = ("profit", "unused limit", "free limit", "revenue after discount", "amount after the fee", "gain over the book cost", "amount with charges", "pay with bonus")


def both(o, table):
    found = [(p, a, b) for p in table for a in o.cols for b in o.cols if a.name == styled(p[0], o.t.style) and b.name == styled(p[1], o.t.style)] if o.t.shape == "data" else []
    if not found:
        raise No
    return o.rng.choice(found)


def n_minus(o):
    p, a, b = both(o, PAIRS)
    new, x, y = o.name(*p[2]), o.call(a), o.call(b)
    return added(o, new, f"{q(a.name)} - {q(b.name)}", [f"add {new}: {x} minus {y}", f"add a column {new} = {a.name} less {b.name}", f"work out {new} as {x} minus {y}", f"take {y} away from {x} and put it in {new}", f"add the {p[3]} ({a.name} - {b.name}) as {new}"], [f"what is the {p[3]} of each {o.t.thing}? It is {x} less {y}. Column {new}"])


def n_known(o):
    """What the words mean is clear from the columns that are there: no reason to ask."""
    p, a, b = both(o, [x for x in PAIRS if x[3] in CLEAR])
    new = o.name(*p[2])
    return added(o, new, f"{q(a.name)} - {q(b.name)}", [f"add the {p[3]} of each {o.t.thing} as {new}", f"add a column {new} with the {p[3]}", f"work out the {p[3]} in a new column {new}"], [f"how much is the {p[3]} on every {o.t.thing}? Put it in {new}"])


def n_plus(o):
    p, a, b = both(o, SUMS)
    new, x, y = o.name(*p[2]), o.call(a), o.call(b)
    return added(o, new, f"{q(a.name)} + {q(b.name)}", [f"add {new}: {x} plus {y}", f"add a column {new} that adds {a.name} and {b.name}", f"put {x} and {y} together in {new}", f"add the {p[3]} ({a.name} + {b.name}) as {new}"])


def n_share(o):
    p, a, b = both(o, SHARES)
    new, x, y = o.name(*p[2]), o.call(a), o.call(b)
    if p[4] == 1:
        return added(o, new, f"{q(a.name)} / {q(b.name)}", [f"add {new}: {x} divided by {y}", f"divide {a.name} by {b.name} into a new column {new}", f"add the {p[3]} ({a.name} / {b.name}) as {new}"])
    return added(o, new, f"{q(a.name)} * 100.0 / {q(b.name)}", [f"add {new}: {x} as a percent of {y}", f"add a column {new}, {a.name} in percent of {b.name}", f"add the {p[3]} as a percent in {new} ({a.name} over {b.name})", f"what percent of {y} is {x}? put it in {new}"])


def n_times(o):
    c, k = o.pick("amount", "balance"), o.rng.choice([5, 7.5, 10, 12.5, 15])
    up, r = o.rng.random() < 0.5, o.call(c)
    if up:
        new = o.name("New " + c.name.replace("_", " "), "After Increase")
        return added(o, new, f"{q(c.name)} * {1 + k / 100:g}", [f"add {new}: {r} raised by {k:g} percent", f"add a column {new} with {c.name} plus {k:g}%"])
    new = o.name("Share Of " + c.name.replace("_", " "), "Levy", "Provision")
    return added(o, new, f"{q(c.name)} * {k:g} / 100", [f"add {new}, which is {k:g} percent of {r}", f"work out {k:g}% of {c.name} in a new column {new}"])


def n_convert(o):
    c, fx = o.pick("amount", "balance"), o.rng.choice([118.5, 120, 121.75, 122])
    if c.name.upper().startswith("USD"):
        raise No
    new = o.name("Usd Value", "In Dollars")
    return added(o, new, f"{q(c.name)} / {fx:g}", [f"convert {o.call(c)} to dollars at {fx:g} taka a dollar, in {new}", f"add {new}: {c.name} in USD, using a rate of {fx:g}"])


def n_interest(o):
    b, r = o.pick("balance"), o.pick("rate")
    x, y = o.call(b), o.call(r)
    word, div, names = o.rng.choice([("one year", "", ["Annual Interest", "Interest Year"]), ("a year", "", ["Yearly Income", "Interest"]), ("one month", " / 12", ["Monthly Interest", "Interest Month"]), ("one quarter", " / 4", ["Quarter Interest"]), ("one day (365 days a year)", " / 365", ["Interest Day", "Per Day"]), ("90 days on a 360-day year", " * 90 / 360", ["Interest 90D"])])
    new = o.name(*names)
    return added(o, new, f"{q(b.name)} * {q(r.name)} / 100{div}", [f"add {new}: the interest on {x} for {word}, {y} is in percent", f"work out the interest for {word} from {x} and {y} (percent) in {new}", f"add a column {new} with {b.name} times {r.name} percent, for {word}",
                                                                                f"add {new}: {x} times {y}, for {word}", f"how much interest does each {o.t.thing} bring in {word}? put it in {new}", f"add the interest of {word} on {b.name} at {r.name} as {new}", f"calculate {new} from {b.name} and {r.name}, the interest for {word}"])


def t_interest(o):
    """A rate is held in percent: the interest in taka is the balance times the rate over 100, in a total as well."""
    b, r, k = o.pick("balance"), o.pick("rate"), o.pick("cat")
    word, div, names = o.rng.choice([("a year", "", ["Yearly Interest", "Interest A Year"]), ("a month", " / 12", ["Interest A Month", "Month Interest"]), ("a day, 365 days a year", " / 365", ["Interest A Day", "Day Interest"])])
    a, by = alias(o, names, [k.name]), o.call(k, False)
    after_totals(o, [k], [("", "", a)])
    return Step(TOTALS, [f"give me the interest for {word} per {by}, from {b.name} and {r.name}: columns {k.name} and {a}", f"show the total interest of {word} by {by} as {k.name} and {a}", f"make a table with the interest for {word} on {o.call(b)} at {o.call(r)} for each {by}, columns {k.name}, {a}"], query(o, [q(k.name), f"SUM({q(b.name)} * {q(r.name)} / 100{div}) AS {q(a)}"], group=q(k.name)), [f"how much interest comes from each {by} in {word}? Columns {k.name} and {a}"], new=[a])


def n_flag(o):
    said, _, sql, c = condition(o, ("cat", "num", "num", "blank"))
    yes, no = o.rng.choice([("Yes", "No"), ("Y", "N"), ("Check", "OK"), ("1", "0"), ("High", "Normal")])
    new = o.name("Flag", "Marked", "To Check", "Is Special")
    return added(o, new, f"CASE WHEN {sql} THEN {lit(yes)} ELSE {lit(no)} END", [f"add a column {new}: {yes} when {said}, otherwise {no}", f"add {new} that says {yes} if {said} and {no} if not", f"mark the {o.things} where {said}: a column {new} with {yes} or {no}"], kind="text")


def n_levels(o):
    c = o.pick(*MONEY, "count", "rate")
    v = sorted(float(x) for x in o.values(c))
    a, b = nice(v[int(len(v) * 0.35)]), nice(v[int(len(v) * 0.7)])
    if a >= b:
        raise No
    low, mid, high = o.rng.choice([("Small", "Medium", "Large"), ("Low", "Middle", "High"), ("C", "B", "A"), ("Light", "Normal", "Heavy")])
    new, r, m = o.name("Size Class", "Band", "Tier", "Bracket"), o.call(c), c.kind in MONEY
    x, y = number(o.rng, a, m), number(o.rng, b, m)
    return added(o, new, f"CASE WHEN {q(c.name)} >= {plain(b)} THEN {lit(high)} WHEN {q(c.name)} >= {plain(a)} THEN {lit(mid)} ELSE {lit(low)} END",
                 [f"add {new} from {r}: {high} from {y} up, {mid} from {x} up, {low} below that", f"add a column {new}: {low} when {r} is under {x}, {mid} from {x} to under {y}, {high} for {y} or more", f"group the {o.things} by {r} in {new}, {high} for {y} and above, {mid} for {x} and above, else {low}"], kind="text")


def n_bin(o):
    c = o.pick("rate", "count", "amount")
    v = sorted(float(x) for x in o.values(c))
    edges = sorted({nice(v[int(len(v) * p)]) for p in ([0.3, 0.7] if o.rng.random() < 0.6 else [0.25, 0.5, 0.75])})
    if len(edges) < 2:
        raise No
    new, r = o.name("Range", "Bucket No", c.name.replace("_", " ") + " Range"), o.call(c)
    e = either([number(o.rng, x, False) for x in edges])
    o.cols = o.cols + [Col(new, "text", [])]
    return Step(CALC, [f"put {r} into groups with edges at {e}, in a new column {new}, with the app's own labels", f"add {new} with the app's bands for {c.name}, cut at {e}", f"band {r} at {e} using the app's labels, call it {new}"], f"Table.Bin(Prev, {s(c.name)}, {s(new)}, {lst(f'{x:.1f}' for x in edges)})", new=[new])


def n_rank(o):
    c, g = o.pick("amount", "balance", "count"), o.pick("cat")
    whole = o.rng.random() < 0.35
    func = o.rng.choice(["Rank", "Rank", "RunningTotal"])
    r, x = o.call(c), o.call(g, False)
    part = "" if whole else g.name
    if func == "Rank":
        new = o.name("Position No", "Rank", "Place")
        tail = "in the whole table" if whole else o.rng.choice([f"within each {x}", f"inside every {x}", f"separately for each {x}"])
        orders = [f"rank the {o.things} by {r} {tail}, largest first, in a column {new}", f"add {new}: the rank of {c.name} {tail}, 1 is the biggest"]
    else:
        new = o.name("Running Total", "Cumulative", "So Far")
        tail = "over the whole table" if whole else f"for each {x}"
        orders = [f"add a running total of {r} {tail}, starting with the largest, in {new}", f"add {new}, {c.name} added up step by step {tail}, largest first"]
    o.cols = o.cols + [Col(new, "new", [])]
    return Step(CALC, orders, f"Table.Window(Prev, {s(func)}, {s(part)}, {s(c.name)}, {s(new)})", new=[new])


PARTS = {"Year": "year", "Quarter": "quarter", "Month": "month name", "MonthNumber": "month number", "DayName": "weekday name", "FiscalYear": "fiscal year", "FiscalQuarter": "fiscal quarter", "DayOfMonth": "day of the month"}


def n_parts(o):
    c, parts = o.pick("date", "due"), o.rng.sample(list(PARTS), o.rng.choice([1, 1, 2]))
    fiscal = any(p.startswith("Fiscal") for p in parts)
    start, month = o.rng.choice([(7, "July"), (7, "July"), (1, "January"), (4, "April")]) if fiscal else (7, "")
    tell = o.rng.choice([f". The fiscal year starts in {month}, the week on Sunday", f" (fiscal year from {month}, weeks start on Sunday)"]) if fiscal else ""
    said = either([PARTS[p] for p in parts])
    o.cols = o.cols + [Col("?", "none", [])]
    return Step(CALC, [f"add the {said} of {o.call(c)} with the app's date parts{tell}", f"split {c.name} into {said} using the app's date parts{tell}", f"take the {said} out of {c.name}, app date parts and their usual names{tell}"],
                f"Table.SplitDate(Prev, {s(c.name)}, {cols(parts)}, calendar = {{fy_start_month = {start}, week_start = \"Sun\"}})")


def n_periods(o):
    if o.t.shape != "wide" or any(c.kind != "period" for c in o.cols[1:]):
        raise No
    heads = o.cols[1:]
    a, b, way = heads[0], heads[-1], o.rng.choice(["sum", "sum", "change", "pct", "avg"])
    if way == "sum":
        new = o.name("All Periods", "Total", "Sum")
        return added(o, new, " + ".join(q(h.name) for h in heads), [f"add {new} with {either([h.name for h in heads])} added up", f"add a column {new}, the sum of all the {plural(o.t.period)}", f"total the {plural(o.t.period)} on each row in {new}"])
    if way == "avg":
        new = o.name("Average", "Mean")
        return added(o, new, f"({' + '.join(q(h.name) for h in heads)}) / {len(heads)}.0", [f"add {new}: the average of {either([h.name for h in heads])}", f"add a column {new} with the average over the {plural(o.t.period)}"])
    if way == "change":
        new = o.name("Change", "Difference", "Move")
        return added(o, new, f"{q(b.name)} - {q(a.name)}", [f"add {new}: how much {b.name} is above {a.name}", f"add the change from {a.name} to {b.name} as {new}"])
    new = o.name("Change Pct", "Growth")
    return added(o, new, f"({q(b.name)} - {q(a.name)}) * 100.0 / {q(a.name)}", [f"add {new}: the growth from {a.name} to {b.name} in percent", f"by how many percent did each {o.cols[0].name} change between {a.name} and {b.name}? column {new}", f"add {new}, the percent change from {a.name} to {b.name}"])


# ---- totals

def measure(o, but=()):
    """One figure of a group: (how it is said, the query's words, names it may get)."""
    rng = o.rng
    kind = rng.choice(["sum", "sum", "sum", "count", "count", "avg", "min", "max", "rate", "rate", "distinct"])
    if kind == "count":
        n = plural(o.t.thing).capitalize()
        return f"the number of {o.things}", "COUNT(*)", [n, "Count", "How Many", "No Of " + n]
    if kind == "rate":
        r, b = o.pick("rate", but=but), o.pick("balance")
        return f"the average {o.call(r, False)}", f"SUM({q(r.name)} * {q(b.name)}) / SUM({q(b.name)})", ["Avg Rate", "Average Rate", "Mean " + r.name.replace("_", " ")]
    if kind == "distinct":
        c = o.pick("cat", "name", but=but)
        return f"how many different {c.name} values there are", f"COUNT(DISTINCT {q(c.name)})", ["Different", "Distinct " + c.name.replace("_", " ")]
    c = o.pick("amount", "balance", "count", "limit", but=but)
    r, w = o.call(c, False), c.name.replace("_", " ")
    if kind == "sum":
        return rng.choice([f"the total {r}", f"the sum of {r}"]), f"SUM({q(c.name)})", ["Total", c.name, "Sum Of " + w, "Total " + w]
    if kind == "avg":
        return f"the average {r}", f"AVG({q(c.name)})", ["Average", "Avg " + w]
    big = rng.choice(["largest", "highest", "biggest"]) if kind == "max" else rng.choice(["smallest", "lowest"])
    return f"the {big} {r}", f"{kind.upper()}({q(c.name)})", [big.capitalize(), f"{kind.capitalize()} {w}"]


def alias(o, words, taken):
    w = o.rng.choice(words)
    n = w if w in o.names() else styled(w, o.rng.choices(["snake", "space", "camel"], [6, 2, 1])[0])
    if n.lower() in [t.lower() for t in taken]:
        raise No
    return n


def query(o, select, more="", group=None):
    text = f"SELECT {', '.join(select)} FROM self{more}" + (f" GROUP BY {group}" if group else "")
    return f"Table.Sql(Prev, {s(text)})"


def grouped(o, extra=None):
    rng = o.rng
    keys = [o.pick("cat")]
    if rng.random() < 0.25:
        keys.append(o.pick("cat", but=(keys[0].name,)))
    figures, taken = [], [k.name for k in keys]
    for _ in range(rng.choice([1, 1, 1, 2, 2, 3])):
        said, sql, names = measure(o, but=[k.name for k in keys])
        if sql in [f[1] for f in figures]:
            raise No
        a = alias(o, names, taken)
        taken.append(a)
        figures.append((said, sql, a))
    group = ", ".join(q(k.name) for k in keys)
    select = [q(k.name) for k in keys] + [f"{f[1]} AS {q(f[2])}" for f in figures]
    by = either([o.call(k, False) for k in keys])
    said = either([f[0] for f in figures])
    names = either([k.name for k in keys] + [f[2] for f in figures])
    end = rng.choice([", no grand total", ", without a total row", ". No grand total row", "", ""])
    return keys, figures, group, select, by, said, names, end


def after_totals(o, keys, figures):
    o.cols = [k for k in keys] + [Col(f[2], "new", []) for f in figures]
    o.plain_rows = False


def t_group(o):
    keys, figures, group, select, by, said, names, end = grouped(o)
    after_totals(o, keys, figures)
    return Step(TOTALS, [f"give me {said} by {by}, with the columns {names}{end}", f"make a table of {said} for each {by}: {names}{end}", f"total it up by {by}: {said}, columns {names}{end}", f"use SQL to get {said} per {by} (columns {names}){end}", f"summarise by {by}, showing {said} as {names}{end}"],
                query(o, select, group=group), [f"what is {said} per {by}? Columns {names}{end}", f"{said} by {by}, columns {names}{end}", f"I want one row per {by} with {said}. Call the columns {names}{end}"], new=[f[2] for f in figures])


def t_short(o):
    """No names given: the group column and a plain name."""
    k = o.pick("cat")
    said, sql, names = measure(o, but=(k.name,))
    a = styled(names[-1], o.t.style if o.t.style != "lower" else "snake")
    if a.lower() == k.name.lower():
        raise No
    after_totals(o, [k], [(said, sql, a)])
    by = o.call(k, False)
    return Step(TOTALS, [f"show {said} by {by}", f"give me {said} for each {by}", f"summarise {said} per {by}"], query(o, [q(k.name), f"{sql} AS {q(a)}"], group=q(k.name)), [f"what is {said} per {by}?", f"{said} by {by}"])


def t_where(o):
    cond, r, sql, c = condition(o, ("cat", "cat", "num", "blank"))
    keys, figures, group, select, by, said, names, end = grouped(o)
    if sql is None or c.name in [k.name for k in keys]:
        raise No
    after_totals(o, keys, figures)
    return Step(TOTALS, [f"give me {said} by {by}, only where {cond}. Columns {names}{end}", f"for the {o.things} where {cond}, show {said} per {by} as {names}{end}", f"count only rows where {cond} and make a table of {said} by {by}, columns {names}{end}"],
                query(o, select, f" WHERE {sql}", group), [f"what is {said} per {by} if {cond}? Columns {names}{end}"], new=[f[2] for f in figures])


def t_having(o):
    k = o.pick("cat")
    c = o.pick("amount", "balance", "count")
    count = o.rng.random() < 0.4
    data = {}
    for g, v in zip(o.t.data(o.t.col(k.name)), o.t.data(o.t.col(c.name))) if c in o.t.cols and k in o.t.cols and o.plain_rows else []:
        data.setdefault(g, []).append(float(v or 0))
    totals = sorted(len(v) if count else sum(v) for v in data.values())
    if len(totals) < 3 or o.t.shape != "data":
        raise No
    x = (totals[0] + totals[-1]) // 2 if count else nice((totals[0] + totals[-1]) / 2)
    if not totals[0] < x < totals[-1]:
        raise No
    words = [plural(o.t.thing).capitalize(), "Count"] if count else ["Total", c.name]
    a, sql = alias(o, words, [k.name]), "COUNT(*)" if count else f"SUM({q(c.name)})"
    what = o.things if count else o.call(c, False)
    n = number(o.rng, x, not count and c.kind != "count")
    more = o.rng.random() < 0.7
    than = "more than" if more else "less than"
    end = o.rng.choice([", no grand total", "", ". No total row"])
    after_totals(o, [k], [("", "", a)])
    line = f'Table.Sql(Prev, {s(f"SELECT {q(k.name)}, {sql} AS {q(a)} FROM self GROUP BY {q(k.name)} HAVING {sql} {chr(62) if more else chr(60)} {plain(x)}")})'
    return Step(TOTALS, [f"list every {k.name} with {than} {n} {what} in all, columns {k.name} and {a}{end}", f"show only the {k.name} values that have {than} {n} {what} in total, as {k.name} and {a}{end}", f"with SQL, find each {o.call(k, False)} whose total {what} is {than} {n}: {k.name} and {a}{end}"],
                line, [f"which {o.call(k, False)} has {than} {n} {what} altogether? Columns {k.name}, {a}{end}"], new=[a])


def t_order(o):
    k = o.pick("cat")
    said, sql, names = measure(o, but=(k.name,))
    a, down, n = alias(o, names, [k.name]), o.rng.random() < 0.75, o.rng.choice([0, 0, 2, 3])
    if "different" in said or "COUNT" in sql or n >= len(k.values):
        raise No
    by, first = o.call(k, False), o.rng.choice(["largest first", "highest first", "biggest on top"] if down else ["smallest first", "lowest first"])
    end = o.rng.choice([", no grand total", ". No total row", ""])
    tail = f" ORDER BY {sql}{' DESC' if down else ''}" + (f" LIMIT {n}" if n else "")
    after_totals(o, [k], [(said, sql, a)])
    line = f'Table.Sql(Prev, {s(f"SELECT {q(k.name)}, {sql} AS {q(a)} FROM self GROUP BY {q(k.name)}{tail}")})'
    if n:
        orders = [f"show the {n} {k.name} values with {'most' if down and 'total' in said else 'the ' + ('highest' if down else 'lowest')} {said.removeprefix('the ')}, {first}: columns {k.name} and {a}{end}", f"give me {said} by {by}, only the {'top' if down else 'bottom'} {n}, {first}, as {k.name} and {a}{end}"]
    else:
        orders = [f"give me {said} by {by}, {first}, in columns {k.name} and {a}{end}", f"make a table of {said} per {by} sorted {first}: {k.name}, {a}{end}"]
    return Step(TOTALS, orders, line, how="rows", new=[a])


def t_all(o):
    figures, taken = [], []
    for _ in range(o.rng.choice([1, 2, 2, 3])):
        said, sql, names = measure(o)
        if sql in [f[1] for f in figures]:
            raise No
        a = alias(o, names, taken)
        taken.append(a)
        figures.append((said, sql, a))
    said = either([f"{f[0]} as {f[2]}" for f in figures])
    after_totals(o, [], figures)
    return Step(TOTALS, [f"give me one row for the whole table: {said}", f"make a single line with {said}", f"work out {said} over everything, one row"], query(o, [f"{f[1]} AS {q(f[2])}" for f in figures]), new=taken)


def t_check(o):
    c = o.pick("amount", "balance")
    if not o.plain_rows or c not in o.t.cols:
        raise No
    x = sum(round(float(v or 0) * 100) for v in o.t.data(c)) / 100
    n = o.rng.choice([f"{x:,.2f}", f"{x:.2f}"])
    return Step(TOTALS, [f"check that {o.call(c)} adds up to {n}, and stop if it does not", f"add a check: the total of {c.name} must be {n}", f"make the steps stop unless {c.name} totals {n}"], f"Check.Total(Prev, {s(c.name)}, {x:.2f})", [f"{c.name} should come to {n}. Stop if it is anything else"])


# ---- banking

def b_date(o):
    d = o.rng.choice([dt.date(2026, 6, 30), dt.date(2026, 3, 31), dt.date(2025, 12, 31), dt.date(2026, 5, 31)])
    return d.isoformat(), day(o.rng, d)


def b_bucket(o):
    c, (d, said) = o.pick("due"), b_date(o)
    new = o.name("Maturity Bucket", "Tenor", "Time Band")
    all_rules = [("Up to 1 Month", 30), ("Up to 3 Months", 90), ("Up to 6 Months", 180), ("Up to 1 Year", 365), ("Up to 3 Years", 1095), ("Up to 5 Years", 1825)]
    rules = sorted(o.rng.sample(all_rules, o.rng.choice([1, 2, 3])), key=lambda r: r[1])
    over, late, none = "Over " + rules[-1][0][6:], o.rng.choice(["Overdue", "Past Due", "Expired"]), o.rng.choice(["On Demand", "Sight", "No Date"])
    text = either([f"{a} ({n} days)" for a, n in rules])
    rule = lst(rec(label=s(a), max_days=n) for a, n in rules)
    line = f'Bank.MaturityBucket(Prev, mat_col = {s(c.name)}, cutoff_date = {s(d)}, bucket_def = {{name = "Buckets", null_long_label = "Long", null_sight_label = {s(none)}, overdue_label = {s(late)}, overflow_label = {s(over)}, rules = {rule}}}, null_as_sight = true, new_col = {s(new)})'
    return Step(BANK, [f"put each {o.t.thing} in a maturity bucket by {o.call(c)} as of {said}, in {new}. Buckets: {text}, and {over} for the rest. Late ones are {late}, blank dates go to {none}", f"add maturity buckets in a column {new}, counted from {said} on {c.name}: {text}, then {over}. Dates already gone are called {late} and an empty date is {none}"], line, new=[new])


def b_band(o):
    c, new = o.pick("rate"), o.name("Rate Slab", "Rate Band", "Pricing Band")
    a, b, k = o.rng.choice([(0, 12, 2), (0, 15, 1), (0, 20, 5), (4, 16, 2), (0, 25, 5)])
    line = f'Bank.RateBand(Prev, rate_col = {s(c.name)}, band_def = {{lower_inclusive = false, mode = {{Fixed = {{end_pct = {b:.1f}, start_pct = {a:.1f}, step_pct = {k:.1f}}}}}, name = "Bands", numbered = true}}, new_col = {s(new)})'
    return Step(BANK, [f"put {o.call(c)} into rate bands of {k} percent from {a} to {b} percent, in a column {new}", f"add rate bands {new}: {a}% to {b}% in steps of {k}%, on {c.name}"], line, new=[new])


def b_limit(o):
    a, b, k = o.pick("limit"), o.pick("balance"), o.rng.choice([10, 20, 40, 50, 75])
    line = f"Bank.LimitUtilisation(Prev, limit_col = {s(a.name)}, bal_col = {s(b.name)}, ccf_pct = {k:.1f})"
    return Step(BANK, [f"work out limit utilisation from {a.name} and {b.name} with a credit conversion factor of {k} percent", f"show how much of {o.call(a)} is used by {o.call(b)}, the unused part counts for {k}%", f"add the limit usage and exposure, CCF {k}%", f"work out how far the limits are drawn, unused part at {k} percent", f"add the use of each limit with {k}% of the undrawn part counted"], line, [f"how much of its limit has every {o.t.thing} used? Count the free part at {k} percent", f"limit utilisation please, credit conversion factor {k}%"])


def b_shock(o):
    b, r, m, (d, said) = o.pick("balance"), o.pick("rate"), o.pick("due"), b_date(o)
    bps = o.rng.choice([-200, -100, -75, 25, 50, 75, 150, 200, 250])
    way = f"rates {'rise' if bps > 0 else 'fall'} by {abs(bps)} basis points"
    way2 = o.rng.choice([way.replace("rise", "go up").replace("fall", "go down"), f"a shock of {bps:+} bps"])
    sides = [c for c in o.cols if set(c.values) == {"Asset", "Liability"}]
    side = s(sides[0].name) if sides else "none"
    tell = o.rng.choice([f"{sides[0].name} says asset or liability", f"the side is in {sides[0].name}"]) if sides else "there is no side column"
    if o.rng.random() < 0.55:
        line = f"Bank.RateShock(Prev, bal_col = {s(b.name)}, rate_col = {s(r.name)}, mat_col = {s(m.name)}, cutoff_date = {s(d)}, shock_bps = {bps:.1f}, side_col = {side}, reprice_col = none, beta_file = none, product_col = none, floor_pct = none)"
        rest = o.rng.choice(["no beta file, repricing date, product column or floor", "without a repricing date, beta file, product or floor"])
        return Step(BANK, [f"work out the change in net interest income for {way2} from {said}, {tell}, {rest}", f"show the NII effect of {way2}, as of {said}, {tell}, {rest}"], line, [f"what does net interest income do if {way}? Start from {said}. {capital(tell)}. {capital(rest)}", f"how does NII change when {way}, counted from {said}? {capital(tell)}, {rest}"])
    k, y = o.rng.choice([1, 2, 4, 12]), o.rng.choice([0.0833, 0.25, 1.0])
    line = f"Bank.Duration(Prev, bal_col = {s(b.name)}, rate_col = {s(r.name)}, mat_col = {s(m.name)}, cutoff_date = {s(d)}, compounding_freq = {k}, shock_bps = {bps:.1f}, default_sight_years = {y}, side_col = {side})"
    return Step(BANK, [f"work out duration and the change in economic value for {way2} as of {said}, compounding {k} time{'s' if k > 1 else ''} a year, items without a date count as {y} years, {tell}", f"duration, DV01 and EVE for {way2}, from {said}, compounding {k} a year, sight items {y} years, {tell}"], line)


SINGLE = [(f_value, 9), (f_not_value, 9), (f_list, 8), (f_number, 7), (f_out, 5), (f_between, 4), (f_date, 7), (f_blank, 4), (f_text, 3), (f_two, 8), (f_or, 8), (f_sort, 5), (f_sort2, 4), (f_top, 6), (f_rows, 4),
          (c_keep, 6), (c_drop, 9), (c_move, 8), (c_rename, 4), (c_rename2, 3), (c_copy, 2), (c_index, 3), (c_type, 2), (c_unpivot, 6),
          (k_round, 6), (k_upper, 4), (k_distinct, 4), (k_trim, 5), (k_fill, 4), (k_number, 4), (k_date, 6), (k_split, 5), (k_repeat, 4), (k_names, 6),
          (n_unit, 5), (n_minus, 7), (n_known, 5), (n_plus, 4), (n_share, 9), (n_times, 4), (n_convert, 2), (n_interest, 22), (n_flag, 6), (n_levels, 6), (n_bin, 4), (n_rank, 6), (n_parts, 5), (n_periods, 7),
          (t_group, 30), (t_short, 7), (t_where, 14), (t_having, 9), (t_order, 9), (t_all, 5), (t_check, 4),
          (t_interest, 10), (b_bucket, 12), (b_band, 9), (b_limit, 14), (b_shock, 16)]

# steps that may come after or before others in one request
CHAINED = [f_out, f_between, f_sort2, f_or, n_levels, n_rank, n_times, n_unit, n_parts, c_type, c_unpivot, c_unpivot, c_rename2, c_copy, k_distinct, t_where, t_all, f_top, f_top, f_top, f_value, f_value, f_not_value, f_not_value, f_list, f_number, f_date, f_blank, f_two, f_sort, f_rows, c_keep, c_drop, c_drop, c_move, c_rename, c_rename, c_index, c_unpivot, k_round, k_round, k_upper, k_trim, k_trim, k_fill, k_fill, k_number, k_number, k_date, k_date, k_repeat, k_split,
           n_unit, n_minus, n_plus, n_share, n_share, n_interest, n_interest, t_interest, n_flag, n_periods, t_group, t_group, t_short, t_order]


def scope(o):
    """The rows a longer request is about, said before what to do with them: (the words, with the rest to follow, the command)."""
    rng = o.rng
    if rng.random() < 0.6:
        c = o.pick("cat")
        v = rng.choice(c.values)
        x, line = o.value(c, v), table_filter([rec(column=s(c.name), op=s("Equals"), value=s(v))])
        return rng.choice([f"for the {x} {o.things} only, ", f"for {o.call(c, False)} {x}, ", f"only for {x}: ", f"take just the {x} {o.things} and ", f"looking only at {x} in {c.name}, ", f"of the {x} {o.things}, keep nothing else, and "]), line
    said, r, _, _ = condition(o, ("num", "num", "date", "blank"))
    return rng.choice([f"for the {o.things} where {said}, leaving the others out, ", f"take only the rows where {said} and ", f"keep to the {o.things} where {said} and "]), table_filter([r])


def commands_in(lines):
    out = []
    for line in lines:
        name = re.match(r"\w+\.\w+", line).group()
        if name not in out:
            out.append(name)
    return out

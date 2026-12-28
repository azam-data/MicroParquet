"""Requests about the pages: measures, pivots, charts, KPI cards and the model; and requests the model should ask about."""

import re

from say import args, cols, day, either, lit, lst, number, plural, rec, s
from steps import MONEY, No, Open, PAIRS, SHARES

MEASURES, PIVOTS, VISUALS, MODEL, ASK = "Measures", "Pivots", "Charts", "Model and KPIs", "Should ask first"


class Page:
    def __init__(self, area, orders, lines, before="", asks=(), new=()):
        self.area, self.orders, self.lines = area, list(orders), lines if isinstance(lines, list) else [lines]
        self.before, self.asks, self.new = before, list(asks), list(new)


def of(o, c):
    """A column as a formula writes it: Table[Column]."""
    t = o.t.name
    return f"{t if re.fullmatch(r'[A-Za-z_][A-Za-z0-9_]*', t) else chr(39) + t + chr(39)}[{c.name}]"


def called(o, name):
    return o.rng.choice([f"called {name}", f"named {name}", f"\"{name}\"", f"with the name {name}", name])


def title(*words):
    return " ".join(words)


# ---- measures

def formula(o):
    """One figure over the whole table: (how it is said, the formula, a name for it)."""
    rng = o.rng
    kind = rng.choice(["sum", "sum", "sum", "count", "rate", "rate", "avg", "max", "min", "part", "part", "part"])
    if kind == "count":
        c = o.pick("id")
        return rng.choice([f"the number of {o.things}", f"how many {o.things} there are", f"a count of {c.name}"]), f"COUNT({of(o, c)})", f"{rng.choice(['Number of', 'No of', 'All'])} {o.things}"
    if kind == "rate":
        r, b = o.pick("rate"), o.pick("balance")
        return rng.choice([f"the average {o.call(r, False)}", f"{o.call(r)} averaged, weighted by {o.call(b)}", f"the weighted average of {r.name}"]), f"WAVG({of(o, r)}, {of(o, b)})", rng.choice(["Avg Rate", "Mean Rate", "Book Rate", "Weighted Rate"])
    c = o.pick("amount", "balance", "limit", "count")
    r, w = o.call(c, False), c.name.replace("_", " ")
    if kind == "part":
        g = o.pick("cat")
        v = rng.choice(g.values)
        if any(x in v for x in "\"'"):
            raise No
        x = o.value(g, v)
        return rng.choice([f"the total {r} where {o.call(g)} is {x}", f"{r} of the {x} {o.things} only", f"the sum of {c.name} for {x}"]), f'CALCULATE(SUM({of(o, c)}), {of(o, g)} = "{v}")', f"{v} {w}"
    say = {"sum": [f"the total {r}", f"the sum of {c.name}", f"{r} added up"], "avg": [f"the average {r}"], "max": [f"the biggest single {r}", f"the highest {r}"], "min": [f"the smallest {r}", f"the lowest {r}"]}[kind]
    word = {"sum": rng.choice(["Total", "All", "Sum of"]), "avg": "Average", "max": rng.choice(["Biggest", "Top"]), "min": rng.choice(["Smallest", "Least"])}[kind]
    return rng.choice(say), f"{ {'sum': 'SUM', 'avg': 'AVG', 'max': 'MAX', 'min': 'MIN'}[kind] }({of(o, c)})", f"{word} {w}"


def own_name(o, name):
    return o.rng.choice([name, name, name.lower().capitalize(), o.rng.choice(["Headline", "Main Figure", "Key Number", "ALCO Figure", "Board Number"])])


SHOWN = [("Percent", ["shown as a percent", "in percent", "formatted as a percent"]), ("Integer", ["shown without decimals, as a whole number"]), ("Currency", ["shown as money", "in currency format"])]


def m_add(o):
    said, f, name = formula(o)
    name, more, tail = own_name(o, name), "", ""
    if o.rng.random() < 0.15:
        fmt, words = SHOWN[2] if "SUM" in f and "Qty" not in f else SHOWN[1]
        more, tail = f', format = "{fmt}"', ", " + o.rng.choice(words)
    return Page(MEASURES, [f"add a measure {called(o, name)}: {said}{tail}", f"make a measure {called(o, name)} for {said}{tail}", f"create a measure {name} that gives {said}{tail}", f"set up {name} as a measure, {said}{tail}"], f"Measure.Add({s(name)}, {s(f)}{more})", asks=[f"I need a measure {name}, {said}{tail}", f"new measure {name}: {said}{tail}"], new=[name])


def m_ratio(o):
    a, b = o.pick("amount", "balance"), o.pick("amount", "balance", "limit", "count")
    if a is b:
        raise No
    name = own_name(o, o.rng.choice([f"{a.name.replace('_', ' ')} Share", "Coverage", "Usage Ratio", "Per Unit", f"{a.name.replace('_', ' ')} to {b.name.replace('_', ' ')}"]))
    told, pct = o.rng.random() < 0.55, o.rng.random() < 0.5
    more = (', kind = "Ratio"' if told else "") + (', format = "Percent"' if pct else "")
    tail = (o.rng.choice([", it is a ratio", ". It is a ratio", " as a ratio measure"]) if told else "") + (o.rng.choice([", shown as a percent", ", in percent"]) if pct else "")
    x, y = o.call(a), o.call(b)
    return Page(MEASURES, [f"add a measure {called(o, name)}: total {a.name} over total {b.name}{tail}", f"make a measure {name} that divides {x} by {y}{tail}", f"create {name}, a measure with {a.name} divided by {b.name}{tail}"], f"Measure.Add({s(name)}, {s(f'DIVIDE(SUM({of(o, a)}), SUM({of(o, b)}))')}{more})", new=[name])


def m_first(o):
    """A measure that is there already, for the requests that build on one."""
    c = o.pick("amount", "balance")
    name = o.rng.choice([f"Total {c.name.replace('_', ' ')}", "Book Total", f"All {c.name.replace('_', ' ')}", "Grand Sum"])
    f = f"SUM({of(o, c)})"
    return c, name, f, f"Measure.Add({s(name)}, {s(f)})"


def m_on(o):
    c, base, f, before = m_first(o)
    way = o.rng.choice(["count", "over", "less", "part"])
    told = o.rng.random() < 0.6
    more, tail = (', kind = "Ratio"', o.rng.choice([", it is a ratio", ". It is a ratio"])) if told and way in ("count", "over") else ("", "")
    if way == "count":
        i, name = o.pick("id"), o.rng.choice([f"Average per {o.t.thing}", f"{base} per {o.t.thing}"])
        return Page(MEASURES, [f"add a measure {name}: {base} divided by the number of {o.things}{tail}", f"make a measure {name} that spreads {base} over the count of {i.name}{tail}"], f"Measure.Add({s(name)}, {s(f'DIVIDE([{base}], COUNT({of(o, i)}))')}{more})", before, new=[name, base])
    if way == "part":
        g = o.pick("cat")
        v = o.rng.choice(g.values)
        name = f"{v} only"
        return Page(MEASURES, [f"add a measure {name}: {base} where {o.call(g)} is {o.value(g, v)}", f"make a measure {name} that is {base} but only for {g.name} {v}"], f"Measure.Add({s(name)}, {s(f'CALCULATE([{base}], {of(o, g)} = {chr(34)}{v}{chr(34)})')})", before, new=[name, base])
    d = o.pick("amount", "limit", "balance")
    if d is c:
        raise No
    if way == "over":
        name = o.rng.choice(["Usage", "Cover", f"{base} Ratio"])
        return Page(MEASURES, [f"add a measure {name}: {base} over the total {d.name}{tail}", f"create {name}, a measure that divides {base} by the sum of {o.call(d)}{tail}"], f"Measure.Add({s(name)}, {s(f'DIVIDE([{base}], SUM({of(o, d)}))')}{more})", before, new=[name, base])
    name = o.rng.choice(["Net Position", "Gap", "What Is Left"])
    return Page(MEASURES, [f"add a measure {name}: {base} minus the total {d.name}", f"make a measure {name} that takes the sum of {o.call(d)} off {base}"], f"Measure.Add({s(name)}, {s(f'[{base}] - SUM({of(o, d)})')})", before, new=[name, base])


def m_change(o):
    c, base, f, before = m_first(o)
    way = o.rng.choice(["name", "name", "drop", "formula"])
    if way == "drop":
        return Page(MEASURES, [f"delete the measure {base}", f"remove {base} from the measures", f"take the measure {base} away"], f"Measure.Delete({s(base)})", before, [f"the measure {base} is not needed any more"], [base])
    if way == "name":
        new = o.rng.choice(["Book Size", "Closing Figure", "Headline Total", "Full Amount"])
        return Page(MEASURES, [f"rename the measure {base} to {new}", f"call the measure {base} {new} instead, same formula", f"change the name of {base} on the Measures page to {new}"], f"Measure.Edit({s(base)}, {s(f)}, new_name = {s(new)})", before, new=[base, new])
    said, g, _ = formula(o)
    if g == f:
        raise No
    return Page(MEASURES, [f"change the measure {base} so it gives {said}", f"make {base} show {said} instead"], f"Measure.Edit({s(base)}, {s(g)})", before, new=[base])


# ---- pivots

def figure(o, but=()):
    """One value of a pivot or chart: (how it is said, field, agg, weight)."""
    rng = o.rng
    kind = rng.choice(["Sum", "Sum", "Sum", "Sum", "Count", "WeightedAvg", "WeightedAvg", "Average", "Max", "Min"])
    if kind == "Count":
        c = o.pick("id")
        return rng.choice([f"the number of {o.things}", f"how many {o.things} there are", f"a count of {o.things}"]), c.name, "Count", None
    if kind == "WeightedAvg":
        r, b = o.pick("rate"), o.pick("balance")
        return f"the average {o.call(r, False)}", r.name, kind, b.name
    c = o.pick("amount", "balance", "count", but=but)
    r = o.call(c, False)
    return {"Sum": rng.choice([f"the total {r}", f"the sum of {r}", f"{r} added up"]), "Average": f"the average {r}", "Max": rng.choice([f"the highest {r}", f"the largest single {r}"]), "Min": f"the smallest {r}"}[kind], c.name, kind, None


def value(f):
    return rec(field=s(f[1]), agg=s(f[2]), weight_col=s(f[3]) if f[3] else None)


def pivot(command, name, o, spec, more=()):
    items = [(k, spec[k]) for k in ("rows", "columns", "values", "filters", "row_totals", "column_totals", "sort_by_value") if k in spec]
    return f"Pivot.{command}({s(name)}, {s(o.t.name)}, {args(items + list(more))})"


NAMES = ["Overview", "Summary", "Split", "Board View", "ALCO Table", "Breakdown", "Quick Look", "Sheet A", "Monthly Pack", "Compare"]


def page_name(o, *more):
    if o.rng.random() < 0.3:
        # names that read like a part of the request: all of it is the name
        c, v = o.pick("cat"), o.rng.choice(o.pick("cat").values)
        return o.rng.choice([f"{v} only", f"Only {v}", f"{o.things.capitalize()} by {c.name.replace('_', ' ')}", f"Totals per {c.name.replace('_', ' ')}", f"All {o.things}", f"{v} by month", f"Without {v}"])
    return o.rng.choice([o.rng.choice(NAMES), *more])


def p_base(o, wide=None):
    r = o.pick("cat")
    c = o.pick("cat", but=(r.name,)) if (o.rng.random() < 0.4 if wide is None else wide) else None
    f = figure(o)
    spec = {"rows": cols([r.name])}
    if c:
        spec["columns"] = cols([c.name])
    spec["values"] = lst([value(f)])
    return r, c, f, spec


def p_add(o):
    r, c, f, spec = p_base(o)
    x = o.call(r, False)
    name = page_name(o, f"{r.name.replace('_', ' ')} table", f"By {x}")
    across = f" and {o.call(c, False)} across the top" if c else ""
    return Page(PIVOTS, [f"make a pivot {called(o, name)} with {x} down the side{across}, showing {f[0]}", f"create a pivot {called(o, name)}: {x} in rows{', ' + c.name + ' in columns' if c else ''}, {f[0]} as the value", f"build a pivot {name} with {f[0]} {'by ' + x + ' and ' + o.call(c, False) + ', the second across the top' if c else 'for each ' + x}"], pivot("Add", name, o, spec), asks=[f"pivot {name}: {f[0]} by {x}{across}", f"I want a pivot {called(o, name)}, {f[0]} per {x}{across}"], new=[name])


def p_more(o):
    """Two row fields, two values, a filter, or a total left out."""
    r, c, f, spec = p_base(o, False)
    x, way = o.call(r, False), o.rng.choice(["rows", "values", "filter", "filter", "nototal", "share"])
    name = page_name(o, f"{r.name.replace('_', ' ')} pivot")
    if way == "rows":
        b = o.pick("cat", but=(r.name,))
        spec["rows"] = cols([r.name, b.name])
        said = [f"{x} and then {o.call(b, False)} down the side, with {f[0]}", f"rows by {r.name}, then {b.name} inside it, value is {f[0]}"]
    elif way == "values":
        g = figure(o, (f[1],))
        if g[1:] == f[1:]:
            raise No
        spec["values"] = lst([value(f), value(g)])
        said = [f"{x} in the rows, and both {f[0]} and {g[0]}", f"{f[0]} and {g[0]} for each {x}"]
    elif way == "filter":
        b = o.pick("cat", but=(r.name,))
        vs = o.rng.sample(b.values, min(o.rng.choice([1, 1, 2]), len(b.values) - 1))
        spec["filters"] = lst([rec(field=s(b.name), values=cols(vs))])
        v = either([o.value(b, v) for v in vs])
        said = [f"{f[0]} by {x}, only for {v}", f"{x} in rows and {f[0]}, using only the {o.things} where {b.name} is {either(vs, 'or')}", f"{f[0]} per {x}, limited to {b.name} {v}"]
    elif way == "nototal":
        spec["column_totals"] = "false"
        said = [f"{f[0]} by {x}, without the grand total row", f"{x} in rows and {f[0]}, no total row at the bottom"]
    else:
        if f[2] != "Sum":
            raise No
        spec["values"] = lst([rec(field=s(f[1]), agg=s("Sum"), look="{show_as = \"PctOfGrandTotal\"}")])
        said = [f"{f[0]} by {x}, shown as a percent of the grand total"]
    return Page(PIVOTS, [f"make a pivot {called(o, name)}: {o.rng.choice(said)}", f"create a pivot {name} with {o.rng.choice(said)}", f"add a pivot table {called(o, name)}, {o.rng.choice(said)}"], pivot("Add", name, o, spec), new=[name])


def p_measure(o):
    c, base, f, before = m_first(o)
    r = o.pick("cat")
    name = page_name(o)
    return Page(PIVOTS, [f"make a pivot {called(o, name)} that shows the measure {base} for each {o.call(r, False)}", f"pivot {name}: {r.name} in rows, the measure {base} as the value"], pivot("Add", name, o, {"rows": cols([r.name]), "values": lst([rec(field=s(base), agg=s("Formula"))])}), before, new=[name, base])


def p_change(o):
    r, c, f, spec = p_base(o)
    name = page_name(o, f"{r.name.replace('_', ' ')} pivot")
    before, way = pivot("Add", name, o, spec), o.rng.choice(["columns", "columns", "filter", "filter", "rows", "value", "drop", "name", "total"])
    new, extra = dict(spec), []
    used = [r.name] + ([c.name] if c else [])
    if way == "drop":
        return Page(PIVOTS, [f"delete the pivot {name}", f"remove the pivot table {name}", f"throw away {name} from the Pivots page"], f"Pivot.Delete({s(name)})", before, [f"the pivot {name} can go"], [name])
    if way == "columns":
        b = o.pick("cat", but=used)
        new["columns"] = cols([b.name])
        orders = [f"in the pivot {name}, put {o.call(b)} across the top{' instead of ' + c.name if c else ' as well'}", f"{'change the columns of' if c else 'split'} the pivot {name} {'to' if c else 'by'} {b.name}{'' if c else ' across the top'}"]
    elif way == "filter":
        b = o.pick("cat", but=used)
        v = o.rng.choice(b.values)
        new["filters"] = lst([rec(field=s(b.name), values=cols([v]))])
        orders = [f"in the pivot {name}, count only {o.value(b, v)} in {b.name}", f"filter the pivot {name} to {b.name} {v}", f"make {name} use only the {o.things} where {o.call(b)} is {o.value(b, v)}"]
    elif way == "rows":
        b = o.pick("cat", but=used)
        new["rows"] = cols([b.name])
        orders = [f"show {name} by {o.call(b, False)} instead of by {r.name}", f"in the pivot {name}, replace {r.name} with {b.name} in the rows"]
    elif way == "value":
        g = figure(o, (f[1],))
        if g[1:] == f[1:]:
            raise No
        new["values"] = lst([value(g)])
        orders = [f"in the pivot {name}, show {g[0]} instead", f"change the value of the pivot {name} to {g[0]}"]
    elif way == "total":
        new["column_totals"] = "false"
        orders = [f"take the grand total row off the pivot {name}", f"hide the total row at the bottom of {name}"]
    else:
        other = page_name(o)
        if other == name:
            raise No
        extra = [("new_name", s(other))]
        orders = [f"rename the pivot {name} to {other}", f"call the pivot {name} {other} from now on"]
        return Page(PIVOTS, orders, pivot("Edit", name, o, new, extra), before, new=[name, other])
    return Page(PIVOTS, orders, pivot("Edit", name, o, new), before, new=[name])


# ---- charts

def visual(command, name, o, spec, more=()):
    items = [(k, spec[k]) for k in ("category", "series", "value", "weight", "agg", "kind", "horizontal", "stack", "top_n") if k in spec]
    return f"Visual.{command}({s(name)}, {s(o.t.name)}, {args(items + list(more))})"


def plot(o, c, f, **more):
    spec = {"category": s(c.name)}
    if f[2] == "Count":
        spec["agg"] = s("Count")
    else:
        spec.update(value=s(f[1]), agg=s(f[2]))
        if f[3]:
            spec["weight"] = s(f[3])
    spec.update(more)
    return spec


KINDS = {"Bar": ["bar chart", "column chart", "bars", "chart"], "Line": ["line chart", "line"], "Donut": ["donut chart", "donut", "doughnut chart"], "Area": ["area chart"]}


def v_add(o):
    kind = o.rng.choice(["Bar", "Bar", "Bar", "Line", "Line", "Donut", "Area"])
    c = o.pick("date") if kind in ("Line", "Area") else o.pick("cat")
    f = figure(o)
    if kind == "Donut" and f[2] not in ("Sum", "Count"):
        raise No
    x, word = o.call(c, False), o.rng.choice(KINDS[kind])
    name = page_name(o, f"{c.name.replace('_', ' ')} chart", f"{x.capitalize()} view")
    spec = plot(o, c, f, **({"kind": s(kind)} if kind != "Bar" else {}))
    if kind == "Bar" and o.rng.random() < 0.2:
        spec["horizontal"], word = "true", "horizontal bar chart"
    by = o.rng.choice([f"by {x}", f"for each {x}", f"per {x}"]) if c.kind == "cat" else o.rng.choice([f"by {x}", f"over {x}"])
    a = "an" if word[0] in "a" else "a"
    word = word if word not in ("bars", "line", "donut") else KINDS[kind][0]
    return Page(VISUALS, [f"make {a} {word} {called(o, name)} with {f[0]} {by}", f"draw {a} {word} {called(o, name)}: {f[0]} {by}", f"add {a} {word} {name} showing {f[0]} {by}"], visual("Add", name, o, spec), asks=[f"{word} {name}, {f[0]} {by}", f"I'd like {a} {word} {called(o, name)} of {f[0]} {by}"], new=[name])


def v_series(o):
    line = o.rng.random() < 0.3
    c = o.pick("date") if line else o.pick("cat")
    b, f = o.pick("cat", but=(c.name,)), figure(o)
    stacked = not line and o.rng.random() < 0.5
    if stacked and f[2] not in ("Sum", "Count"):
        raise No
    x, y = o.call(c, False), o.call(b, False)
    name = page_name(o, f"{x} and {y}")
    spec = plot(o, c, f, series=s(b.name), **({"kind": s("Line")} if line else {}), **({"stack": s("Stacked")} if stacked else {}))
    if line:
        orders = [f"make a line chart {called(o, name)} of {f[0]} by {x}, one line for each {y}", f"draw {name}: {f[0]} over {x} as lines, split by {y}"]
    elif stacked:
        orders = [f"make a stacked bar chart {called(o, name)}: {f[0]} by {x}, split by {y}", f"add stacked bars {called(o, name)}, one bar per {x} and the parts are {y}, showing {f[0]}"]
    else:
        orders = [f"make a bar chart {called(o, name)}: {f[0]} by {x}, a bar for each {y} side by side", f"chart {name} with {f[0]} per {x}, one colour for each {y}", f"draw bars {called(o, name)} of {f[0]} by {x} and {y}, {y} as the colours"]
    return Page(VISUALS, orders, visual("Add", name, o, spec), new=[name])


def v_change(o):
    c, f = o.pick("cat"), figure(o)
    if f[2] not in ("Sum", "Count"):
        raise No
    name = page_name(o, f"{c.name.replace('_', ' ')} chart")
    spec = plot(o, c, f)
    before, way = visual("Add", name, o, spec), o.rng.choice(["flat", "donut", "by", "by", "month", "split", "value", "drop", "name"])
    new, extra = dict(spec), []
    if way == "drop":
        return Page(VISUALS, [f"delete the chart {name}", f"remove {name} from the charts"], f"Visual.Delete({s(name)})", before, [f"I don't need the chart {name}"], [name])
    if way == "flat":
        new["horizontal"] = "true"
        orders = [f"make the bars of {name} horizontal", f"turn the chart {name} on its side, bars going across"]
    elif way == "donut":
        new["kind"] = s("Donut")
        orders = [f"make {name} a donut chart", f"change the chart {name} to a donut"]
    elif way == "by":
        b = o.pick("cat", but=(c.name,))
        new["category"] = s(b.name)
        orders = [f"show the chart {name} by {o.call(b, False)} instead of {c.name}", f"in {name}, put {b.name} on the axis, not {c.name}"]
    elif way == "month":
        b = o.pick("date")
        new.update(category=s(b.name), kind=s("Line"))
        orders = [f"turn {name} into a line chart by {o.call(b, False)}", f"change the chart {name} to a line over {b.name} instead of bars by {c.name}"]
    elif way == "split":
        b = o.pick("cat", but=(c.name,))
        new["series"] = s(b.name)
        orders = [f"split the bars of {name} by {o.call(b, False)}", f"in the chart {name}, give each {b.name} its own colour"]
    elif way == "value":
        g = figure(o, (f[1],))
        if g[1:] == f[1:]:
            raise No
        new = plot(o, c, g)
        orders = [f"let the chart {name} show {g[0]} instead", f"change the value of {name} to {g[0]}"]
    else:
        other = page_name(o)
        if other == name:
            raise No
        return Page(VISUALS, [f"rename the chart {name} to {other}", f"call the chart {name} {other}"], visual("Edit", name, o, new, [("new_name", s(other))]), before, new=[name, other])
    return Page(VISUALS, orders, visual("Edit", name, o, new, extra), before, new=[name])


# ---- model and cards

DASH = ["Main", "Home", "Board", "Page 1", "Key Figures", "June Pack"]
UNITS = [("Crore", "crore"), ("Lakh", "lakh"), ("Million", "million"), ("Thousand", "thousands")]


def d_card(o):
    c, base, f, before = m_first(o)
    name, page = o.rng.choice([base, "Total", "Book", "Where We Stand"]), o.rng.choice(DASH)
    unit, tail = "", ""
    if o.rng.random() < 0.6:
        u, w = o.rng.choice(UNITS)
        unit, tail = f", unit = {s(u)}", o.rng.choice([f" in {w}", f", shown in {w}"])
    card = f"Kpi.Add({s(name)}, {s(page)}, source = {{Measure = {s(base)}}}{unit})"
    if o.rng.random() < 0.55:
        return Page(MODEL, [f"put a KPI card {called(o, name)} on the page {page} that shows the measure {base}{tail}", f"add a KPI card titled {name} to the dashboard page {page} with {base}{tail}", f"show {base} as a card {called(o, name)} on {page}{tail}"], card, before, new=[name, page, base])
    return Page(MODEL, [f"make a measure {base} with the sum of {o.call(c)}, and put it on a KPI card {called(o, name)} on the page {page}{tail}", f"add a KPI card {called(o, name)} on the page {page}{tail} for a new measure {base}, the total of {c.name}"], [before, card], new=[name, page, base])


def d_card_change(o):
    c, base, f, before = m_first(o)
    name, page = o.rng.choice([base, "Total", "Book"]), o.rng.choice(DASH)
    before = [before, f"Kpi.Add({s(name)}, {s(page)}, source = {{Measure = {s(base)}}})"]
    if o.rng.random() < 0.4:
        return Page(MODEL, [f"delete the KPI card {name}", f"remove the card {name} from the dashboard"], f"Kpi.Delete({s(name)})", "\n".join(before), new=[name])
    u, w = o.rng.choice(UNITS)
    return Page(MODEL, [f"show the KPI card {name} in {w}", f"change the unit of the card {name} to {w}"], f"Kpi.Edit({s(name)}, {s(page)}, source = {{Measure = {s(base)}}}, unit = {s(u)})", "\n".join(before), new=[name])


def d_model(o):
    way = o.rng.choice(["link", "link", "link", "asof", "asof", "kind", "kind"])
    if way == "link":
        found = [t for t in o.world if t.shape == "lookup" and any(c.name == t.of for c in o.t.cols)]
        if not found:
            raise No
        t = found[0]
        line = f"Model.Link({s(o.t.name)}, {s(t.name)}, keys = [{{data = {s(t.of)}, lookup = {s(t.key)}}}])"
        orders = [f"link {o.t.name} to {t.name} on {t.of} and {t.key}", f"connect {o.t.name} with {t.name}, {t.of} matches {t.key}", f"join {t.name} to {o.t.name} in the model by the {o.t.col(t.of).say[0]}"]
        if o.rng.random() < 0.2:
            return Page(MODEL, [f"remove the link between {o.t.name} and {t.name}", f"unlink {t.name} from {o.t.name}"], f"Model.RemoveLink({s(o.t.name)}, {s(t.name)})", line)
        return Page(MODEL, orders, line)
    if way == "asof":
        import datetime as dt
        d = o.rng.choice([dt.date(2026, 5, 31), dt.date(2025, 12, 31), dt.date(2026, 4, 30), dt.date(2025, 9, 30), dt.date(2026, 2, 28)])
        w = day(o.rng, d)
        return Page(MODEL, [f"set the as-of date to {w}", f"make {w} the as-of date of the model", f"the balances should be read on {w}, set the as-of date"], f'Model.AsOf("{d:%d/%m/%Y}")')
    c = o.pick("balance", "amount")
    kind, words = ("Balance", ["a balance, not a flow", "a balance on a date"]) if c.kind == "balance" else ("Flow", ["a flow, not a balance", "an amount of a period, a flow"])
    w = o.rng.choice(words)
    return Page(MODEL, [f"mark {c.name} in {o.t.name} as {w}", f"tell the model that {o.call(c)} of {o.t.name} is {w}", f"tag the column {c.name} of {o.t.name} as {w}"], f"Model.ColumnKind({s(o.t.name)}, {s(c.name)}, {s(kind)})")


PAGES = [(m_add, 30), (m_ratio, 10), (m_on, 10), (m_change, 9), (p_add, 18), (p_more, 18), (p_measure, 3), (p_change, 16), (v_add, 17), (v_series, 10), (v_change, 13), (d_card, 11), (d_card_change, 3), (d_model, 11)]


# ---- requests to ask about

GONE = ["religion", "blood group", "marital status", "credit score", "phone number", "postcode", "job title", "nationality", "tax number", "email address", "fathers name", "insurance company", "CO2 output", "satisfaction score", "delivery time", "colour", "weight", "size of the family", "education", "website", "passport number", "wind speed", "floor number", "language", "hair colour", "bank of the payer", "guarantor", "warranty", "discount code", "temperature", "GPS position", "number of children", "union membership", "shoe size", "invoice text", "carbon class", "travel class", "parking space", "expiry of the licence", "previous employer"]
VAGUE = [("good", "good"), ("big", "big"), ("small", "small"), ("strange", "strange"), ("top", "top"), ("old", "old"), ("weak", "weak"), ("suspicious", "suspicious"), ("problem", "a problem"), ("key", "key"), ("slow", "slow"), ("cheap", "cheap"), ("normal", "normal"), ("valuable", "valuable"), ("unusual", "unusual"), ("important", "important"), ("late", "late"), ("heavy", "heavy"), ("expensive", "expensive"), ("inactive", "inactive"), ("best", "best"), ("worst", "worst"), ("risky", "risky"), ("recent", "recent"), ("low", "low")]
CANT = [("print this", "print"), ("post this on Facebook", "post on Facebook"), ("call the first five people on the list", "call people"), ("send an SMS to all of them", "send an SMS"), ("transfer the money", "transfer money"), ("book a meeting about this", "book a meeting"), ("put this in the SharePoint folder", "reach SharePoint"), ("log in to the core banking system and get today's file", "log in to another system"), ("upload the return to the regulator's portal", "upload to a portal"), ("send this to my boss on WhatsApp", "send a WhatsApp message"), ("lock the accounts of these people", "lock accounts"), ("get today's exchange rate from the internet", "read the internet"), ("order new stock", "order stock"), ("ask the branch manager why", "ask another person"), ("sign the report for me", "sign a report"), ("make a video of this", "make a video"), ("scan the paper forms", "scan paper"), ("open an account for the first customer", "open accounts"), ("change the rate in the core system", "change another system"), ("tell me what our competitors charge", "look up other companies"), ("remind me about this on Sunday", "set a reminder"), ("translate the names into French", "translate names")]


def a_gone(o):
    have = " ".join(o.names()).lower()
    x = o.rng.choice([g for g in GONE if g.split()[0] not in have])
    f = figure(o)
    near = either(o.rng.sample([c.name for c in o.cols], 2), "or")
    ask = o.rng.choice([f"show {f[0]} by {x}", f"keep only the {o.things} with a {x}", f"sort by {x}", f"add the {x} of each {o.t.thing}", f"make a pivot of {f[0]} by {x}", f"chart {f[0]} per {x}", f"which {x} has the most {o.things}?", f"count the {o.things} for each {x}"])
    return ask, o.rng.choice([f"{o.t.name} has no column for {x}. Which column should I use, or can you add one?", f"I can't find {x} in the table. Did you mean {near}, or is it in another file?", f"There is no {x} here. Which column holds it?"])


def a_vague(o):
    w, a = o.rng.choice(VAGUE)
    c = o.pick(*MONEY, "count", "rate", "date")
    ask = o.rng.choice([f"keep the {w} {o.things}", f"show me the {w} ones", f"remove the {w} {o.things}", f"how many {w} {o.things} are there?", f"mark the {w} {o.things} in a new column", f"make a measure for the {w} {o.things}", f"only {w} {o.things} please"])
    return ask, o.rng.choice([f"What makes {'an' if o.t.thing[0] in 'aeiou' else 'a'} {o.t.thing} {a}? For example, {c.name} above or below which figure?", f"What counts as {w} here? Tell me the column and the limit, such as {c.name} over an amount you choose.", f"Which {o.things} are {w} for you? I need a rule, for example on {c.name}."])


def a_past(o):
    c = o.pick("amount", "balance", "count")
    years = {x[:4] for d in o.cols if d.kind == "date" for x in o.values(d)}
    if o.t.domain not in ("invoices", "orders", "ledger", "remittance", "bills") and c.kind != "balance" or (len(years) > 1 and c.kind != "balance"):
        raise No
    x, r = o.rng.choice(["2024", "the same month of 2025", "the year before", "the plan", "the target", "the forecast", "last quarter of 2025"]), o.call(c, False)
    ask = o.rng.choice([f"compare {r} with {x}", f"how much is {r} up on {x}?", f"add the growth of {r} against {x}", f"chart {r} next to {x}", f"add a column with the difference to {x}"])
    return ask, o.rng.choice([f"{o.t.name} does not have the figures for {x}. Can you add that file, or tell me where they are?", f"There is nothing in the table for {x}. Where can I find those figures?"])


def a_cant(o):
    ask, what = o.rng.choice(CANT)
    return ask, o.rng.choice([f"I can't {what} from here, only work on the data in the app. Shall I prepare something for you to use instead?", f"The app can't {what}. Do you want me to change or summarise the table instead?"])


def a_rule(o):
    have = " ".join(o.names()).lower()
    c = o.pick("amount", "balance")
    ways = [(f"add the margin of each {o.t.thing}", "What is the margin made of? The table has no cost to take off.", "cost"), (f"add a risk score for each {o.t.thing}", "How should the risk score be worked out? Tell me the columns and the points.", "score"), (f"apply the new rate to {c.name}", "What is the new rate?", ""), (f"take off the commission from {c.name}", "How much is the commission? The table has no column for it.", "commission"), (f"convert {c.name} to euro", "Which exchange rate should I use?", ""), (f"put the {o.things} into the usual groups", "What are the usual groups, and which column decides them?", ""), (f"use the same filter as before", "Which filter do you mean? I have no earlier one to copy.", ""), (f"fix the wrong {o.things}", "What is wrong with them? Tell me which rows and what they should say.", ""), (f"add the penalty on {c.name}", "How is the penalty worked out? Give me the rate or the amount.", "penalty"), (f"round {c.name} the way head office wants it", "How many decimals does head office want, and up, down or to the nearest?", ""), (f"replace the missing figures in {c.name} with an estimate", "How should I estimate them? Give me a value or a rule.", "")]
    ask, question, clash = o.rng.choice(ways)
    if clash and clash in have:
        raise No
    return ask, question


def a_part(o):
    """Something worked out from two columns, of which the table has one."""
    have = [c.name.lower().replace("_", " ").replace(" ", "") for c in o.cols]
    known = ("profit", "gain over the book cost", "revenue per piece", "bill per unit", "taka per dollar", "claims against premium", "fuel per kilometre", "tuition per student", "freight against export value", "wages per hour", "value per piece")
    ways = [(p, there, gone) for p in PAIRS + SHARES if p[3] in known for there, gone in ((p[0], p[1]), (p[1], p[0])) if there.lower().replace(" ", "") in have and gone.lower().replace(" ", "") not in have]
    if o.t.shape != "data" or not ways:
        raise No
    p, there, gone = o.rng.choice(ways)
    ask = o.rng.choice([f"add the {p[3]} of each {o.t.thing}", f"work out the {p[3]}", f"make a measure for the {p[3]}", f"add a column with the {p[3]}", f"which {o.things} have the best {p[3]}?"])
    return ask, o.rng.choice([f"For the {p[3]} I need the {gone.lower()} as well as the {there.lower()}, and {o.t.name} has no column for it. Where can I find it?", f"The table has the {there.lower()} but not the {gone.lower()}. Can you add it, or tell me how to work it out?"])


ASKS = [(a_part, 8), (a_gone, 10), (a_vague, 10), (a_past, 6), (a_cant, 5), (a_rule, 9)]

"""How commands and requests are written: quoting, numbers, dates, and small slips a person makes when typing."""

import datetime as dt
import json
import re

RESERVED = {"limit", "order", "group", "date", "month", "year", "value", "values", "key", "end", "start", "table", "user", "id", "count", "rank", "total", "level", "all", "state", "source", "top", "first", "last"}


def s(x):
    """A text value of the step language."""
    return json.dumps(x, ensure_ascii=False)


def q(name):
    """A column name inside a formula or a query."""
    return name if re.fullmatch(r"[A-Za-z_]\w*", name) and name.lower() not in RESERVED else f'"{name}"'


def lit(x):
    """A text value inside a formula or a query."""
    return "'" + x.replace("'", "''") + "'"


def args(items):
    return ", ".join(f"{k} = {v}" for k, v in items)


def rec(**kw):
    return "{" + args((k.rstrip("_"), v) for k, v in kw.items() if v is not None) + "}"


def lst(items):
    return "[" + ", ".join(items) + "]"


def cols(names):
    return lst(s(n) for n in names)


def plain(x):
    return str(int(x)) if float(x) == int(x) else f"{x:g}" if abs(x) < 1e5 else f"{x:.2f}"


def nice(x):
    """`x` as a person would round it."""
    if abs(x) < 20:
        return round(x * 2) / 2
    size = 10 ** (len(str(int(abs(x)))) - 2)
    return round(x / size) * size


def number(rng, x, money=True):
    """A number as people write it."""
    ways = [f"{x:,.10g}" if x < 1e6 else f"{int(x):,}", plain(x)]
    if money and x >= 1e5 and x % 1e4 == 0:
        ways += [f"{x / 1e5:g} lakh", f"{x / 1e6:g} million"]
    if money and x >= 1e7:
        ways += [f"{x / 1e7:g} crore"] * 2
    if money and 1000 <= x < 1e6 and x % 1000 == 0:
        ways.append(f"{x / 1000:g}k")
    return rng.choice(ways)


def day(rng, d):
    """A date as people write it here: day first."""
    return rng.choice([f"{d.day} {d:%B} {d.year}", f"{d.day} {d:%b} {d.year}", f"{d:%d/%m/%Y}", d.isoformat()])


def either(items, word="and"):
    items = list(items)
    return items[0] if len(items) == 1 else ", ".join(items[:-1]) + f" {word} " + items[-1]


def plural(word):
    return word[:-1] + "ies" if word.endswith("y") and word[-2] not in "aeiou" else word + "s"


def capital(text):
    return text[:1].upper() + text[1:]


BEFORE = ["please ", "can you ", "could you ", "I want to ", "I need you to ", "now ", "ok, ", "next, ", "help me ", "I'd like to "]
AFTER = [", please", " please", " for me", ", thanks", " now"]


# other words for the start of an order, so that the same few do not open every example
OTHER = [("keep only the rows", ["leave only the rows", "limit it to the rows"]), ("keep only", ["leave only", "leave just", "narrow it down to"]), ("show only", ["just show", "limit the table to", "let me see only"]), ("keep the", ["hold on to the", "leave in only the", "stay with the"]), ("remove", ["take away", "strip out", "clear out", "delete"]), ("drop", ["remove", "cut out", "lose"]), ("delete the", ["remove the", "erase the"]), ("add a column", ["create a column", "insert a column", "put in a column", "I need a column"]), ("add a measure", ["define a measure", "set up a measure", "build a measure"]), ("make a measure", ["define a measure", "write a measure"]), ("make a pivot", ["build a pivot", "set up a pivot", "put together a pivot"]), ("create a pivot", ["build a pivot", "prepare a pivot"]), ("make a bar chart", ["draw a bar chart", "plot a bar chart"]), ("sort by", ["order by", "put in order by", "arrange by"]), ("rename", ["change the name of", "relabel"]), ("give me", ["get me", "I need", "work out", "list"]), ("show", ["display", "give me", "present"]), ("turn", ["change", "convert"]), ("work out", ["calculate", "compute"]), ("round", ["round off"])]


def reworded(rng, text):
    if rng.random() < 0.35:
        for old, new in OTHER:
            if text.startswith(old + " "):
                # "change the name of X to Y" and "relabel X to Y" both hold for one column only
                if old == "rename" and " and " in text or old == "round" and text.startswith(("round off", "round up", "round down")):
                    return text
                return rng.choice(new) + text[len(old):]
    return text


# what people write around a request and that changes nothing
FIRST = ["this is for the June pack. ", "for the ALCO paper: ", "quick one. ", "hi, ", "one more thing: ", "my manager wants this. ", "I'm cleaning up this file. ", "ok next. ", "for tomorrow's meeting, ", "sorry, one change: ", "small job: ", "we do this every month. "]
LAST = [" That's all.", " Thanks!", " Nothing else.", " I'll check it after.", " Leave everything else as it is.", " It is for the monthly report."]


def around(rng, text):
    r = rng.random()
    if r < 0.09:
        return rng.choice(FIRST) + text
    if r < 0.15:
        return text.rstrip(".") + ("" if text[-1] == "?" else ".") + rng.choice(LAST)
    return text


def polite(rng, text):
    """An order with the small words people put around it."""
    r = rng.random()
    if r < 0.18:
        head = rng.choice(BEFORE)
        return head + text + ("?" if head.startswith(("can", "could")) and text[-1] not in ".?" else "")
    if r < 0.26 and text[-1] not in ".?":
        return text + rng.choice(AFTER)
    return text


def typed(rng, text, names):
    """The request as typed: capital and full stop, or not, and now and then a slip in a word that is no name."""
    text = text.strip()
    if rng.random() < 0.62:
        text = capital(text)
        if text[-1] not in ".?!":
            text += "."
    elif text.endswith("."):
        text = text[:-1]
    if rng.random() < 0.07:
        known = {w.lower() for n in names for w in re.split(r"\W|_", n)}
        spots = [m for m in re.finditer(r"(?<![\w'\"_])[a-z]{6,}(?![\w'\"_])", text) if m.group() not in known]
        if spots:
            m = rng.choice(spots)
            w, i = m.group(), rng.randrange(1, len(m.group()) - 2)
            slip = rng.choice([w[:i] + w[i + 1] + w[i] + w[i + 2:], w[:i] + w[i + 1:], w[:i] + w[i] + w[i:]])
            text = text[: m.start()] + slip + text[m.end():]
    return text


def month_end(y, m):
    return (dt.date(y + m // 12, m % 12 + 1, 1) - dt.timedelta(days=1))

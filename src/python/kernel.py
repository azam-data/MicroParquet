"""The notebook's Python: one process that stays open, runs the cells it is sent and keeps their variables. It reads one JSON
message a line from the app and answers the same way. Closing the app ends it."""
import sys, os, io, ast, json, time, queue, threading, traceback, linecache, warnings, builtins, _thread

work = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, work)
# the app's own two pipes; anything a library prints by itself goes to the error pipe instead
to_app = os.fdopen(os.dup(1), "w", encoding="utf-8", newline="\n")
os.dup2(2, 1)
from_app = os.fdopen(os.dup(0), "r", encoding="utf-8")
os.dup2(os.open(os.devnull, os.O_RDONLY), 0)
lock = threading.RLock()
MAX_TEXT = 200_000


def send(kind, **fields):
    line = json.dumps(dict(fields, kind=kind)) + "\n"
    with lock:
        to_app.write(line)
        to_app.flush()


now = {"name": "", "code": "", "tree": [], "last": None, "id": 0, "busy": False, "sent": 0, "files": 0}


class Out(io.TextIOBase):
    """print() and errors, sent to the cell that is running."""

    def __init__(self):
        self.held = ""

    def writable(self):
        return True

    def write(self, s):
        self.held += s
        if "\n" in s or len(self.held) > 4000:
            self.flush()
        return len(s)

    def flush(self):
        s, self.held = self.held, ""
        if not s or now["sent"] > MAX_TEXT:
            return
        now["sent"] += len(s)
        if now["sent"] > MAX_TEXT:
            s = s[:1000] + "\n(The rest of what this cell prints is left out: it is too long.)\n"
        send("text", id=now["id"], text=s)


out = Out()
sys.stdout = sys.stderr = out


def no_input(*a, **k):
    raise RuntimeError("input() can't ask here. Put the value in the cell.")


builtins.input = no_input
warnings.filterwarnings("ignore", message=".*non-interactive.*")

try:
    import polars as pl
    import pivotry as helper
except BaseException as e:
    send("failed", message="Python could not load polars, which the pack should have: %s" % e)
    os._exit(1)
sys.modules["microparquet"] = helper


def new_file(ext):
    now["files"] += 1
    return os.path.join(work, "out%d.%s" % (now["files"], ext))


def is_table(v):
    if isinstance(v, (pl.DataFrame, pl.LazyFrame)):
        return True
    pd = sys.modules.get("pandas")
    return pd is not None and isinstance(v, pd.DataFrame)


def kept(how, index=0):
    """The running cell's code up to the statement that shows this result, ending in the call that hands it back; None when
    that statement is inside a loop or a function (its line alone does not say which result)."""
    if now["last"] is not None:
        stmt = now["last"]
    else:
        fr = sys._getframe(1)
        while fr is not None and fr.f_code.co_filename != now["name"]:
            fr = fr.f_back
        if fr is None or fr.f_code.co_name != "<module>":
            return None
        stmt = next((s for s in now["tree"] if s.lineno <= fr.f_lineno <= s.end_lineno), None)
        if not isinstance(stmt, ast.Expr) or not isinstance(stmt.value, ast.Call):
            return None
    code, part = now["code"], stmt.value
    if now["last"] is None:
        f, args = part.func, part.args
        ours = isinstance(f, ast.Attribute) and isinstance(f.value, ast.Name) and f.value.id in ("pivotry", "microparquet")
        called = f.attr if ours else f.id if isinstance(f, ast.Name) else ""
        if called not in ("display", "output", "show") or any(isinstance(a, ast.Starred) for a in args):
            return None
        if called == "show" and how == "show":
            # the call as it stands
            index = None
        else:
            # the numbers given with a chart are its second value
            at = 1 if called == "show" else index
            named = [k.value for k in part.keywords if k.arg in ("data", "result")]
            part = args[at] if at < len(args) else named[0] if named else None
            if part is None:
                return None
    text = ast.get_source_segment(code, part)
    # what stands before the statement, its own line's part too (a; b)
    head = "\n".join(code.split("\n")[: stmt.lineno - 1])
    line = code.split("\n")[stmt.lineno - 1].encode("utf-8")[: stmt.col_offset].decode("utf-8")
    end = text if index is None else "pivotry.%s(%s)" % (how, text)
    return (head + "\n" if head else "") + line + end


def kept_figure(back):
    """The whole cell, and then the chart it left open: the last one, or `back` from the end."""
    head = "" if "plt" in space else "import matplotlib.pyplot as plt\n"
    fig = "plt.gcf()" if back == 1 else "plt.figure(plt.get_fignums()[-%d])" % back
    return "%s%s\npivotry.show(%s)" % (head, now["code"].rstrip(), fig)


def show_table(v, keep=None):
    t = helper._as_table(v)
    path = new_file("parquet")
    t.head(200).write_parquet(path)
    out.flush()
    send("table", id=now["id"], path=path, rows=t.height, keep=keep)


def show_picture(fig, keep=None):
    path = new_file("png")
    fig.savefig(path, format="png", dpi=fig.dpi * 2, facecolor="white", bbox_inches="tight")
    out.flush()
    send("picture", id=now["id"], path=path, keep=keep)
    plt = sys.modules.get("matplotlib.pyplot")
    if plt is not None:
        plt.close(fig)


def is_drawn(v):
    """A piece of a matplotlib chart (what plt.bar(...) gives back): the chart itself is shown, not its text."""
    mpl = sys.modules.get("matplotlib.artist")
    if mpl is None:
        return False
    if isinstance(v, (list, tuple)):
        return len(v) > 0 and any(is_drawn(x) for x in v)
    con = sys.modules.get("matplotlib.container")
    return isinstance(v, mpl.Artist) or (con is not None and isinstance(v, con.Container)) or (hasattr(v, "flat") and getattr(v, "dtype", None) == object and all(is_drawn(x) for x in v.flat))


def display(*values):
    """Shows tables, charts and values under the cell."""
    for i, v in enumerate(values):
        if is_table(v):
            try:
                show_table(v, kept("output", index=i))
                continue
            except Exception:
                pass
        if hasattr(v, "savefig"):
            show_picture(v, kept("show", index=i))
        elif not is_drawn(v):
            print(repr(v))


def show(fig=None, data=None):
    """Shows a chart under the cell (and the numbers given with it). Save as Chart keeps it."""
    import matplotlib.pyplot as plt
    if fig is None:
        fig = plt.gcf()
    if hasattr(fig, "figure") and not hasattr(fig, "savefig"):
        fig = fig.figure
    if not hasattr(fig, "savefig"):
        raise TypeError("show() needs a matplotlib figure (or a seaborn plot), not %s." % type(fig).__name__)
    numbers = None if data is None else helper._as_table(data)
    show_picture(fig, kept("show"))
    if numbers is not None:
        show_table(numbers, kept("output"))


def output(result):
    """Shows the result under the cell. Save as Step keeps it."""
    if not is_table(result):
        raise TypeError("output() needs a table (a Polars or pandas DataFrame), not %s." % type(result).__name__)
    show_table(result, kept("output"))


helper._setup(os.path.join(work, "in.parquet"), None, {})
helper.show, helper.output = show, output
space = {"__name__": "__main__", "pl": pl, "pivotry": helper, "microparquet": helper, "display": display}


def run(m):
    name, code = "cell %d" % m["id"], m["code"]
    now.update(id=m["id"], sent=0, name=name, code=code, tree=[], last=None)
    linecache.cache[name] = (len(code), None, [l + "\n" for l in code.split("\n")], name)
    send("begin", id=m["id"])
    started, ok = time.monotonic(), False
    try:
        now["busy"] = True
        helper._tables.update(m["tables"])
        helper._named(code, space)
        tree = ast.parse(code, name)
        last = None
        now["tree"] = list(tree.body)
        if tree.body and isinstance(tree.body[-1], ast.Expr) and not code.rstrip().endswith(";"):
            stmt = tree.body.pop()
            last = ast.Expression(stmt.value)
        exec(compile(tree, name, "exec"), space)
        if last is not None:
            v = eval(compile(last, name, "eval"), space)
            if v is not None:
                space["_"] = v
                now["last"] = stmt
                display(v)
                now["last"] = None
        plt = sys.modules.get("matplotlib.pyplot")
        if plt is not None:
            left = plt.get_fignums()
            for i, n in enumerate(left):
                show_picture(plt.figure(n), kept_figure(len(left) - i))
        now["busy"] = False
        ok = True
    except KeyboardInterrupt:
        now["busy"] = False
        out.flush()
        send("error", id=m["id"], line=None, message="Stopped. What the cell did before that is kept.", trace="")
    except BaseException as e:
        now["busy"] = False
        out.flush()
        line, tb = None, e.__traceback__
        for fr in traceback.extract_tb(tb):
            if fr.filename == name:
                line = fr.lineno
        text = "%s: %s" % (type(e).__name__, e)
        if isinstance(e, SyntaxError) and e.filename == name:
            line = e.lineno
            text = "%s: %s" % (type(e).__name__, e.msg)
            wrong = code.split("\n")[line - 1].strip() if line and line <= code.count("\n") + 1 else ""
            if wrong[:1] in ("%", "!"):
                text = "\"%s\" is a command of Jupyter itself, not Python, and does not work here. Take the line out." % wrong
        elif isinstance(e, SystemExit):
            text = "The cell called exit(). Press Restart to start Python again."
        while tb is not None and not tb.tb_frame.f_code.co_filename.startswith("cell "):
            tb = tb.tb_next
        trace = "" if tb is None or tb.tb_next is None else "".join(traceback.format_exception(type(e), e, tb))
        send("error", id=m["id"], line=line, message=text, trace=trace[-8000:])
    out.flush()
    send("done", id=m["id"], ok=ok, ms=int((time.monotonic() - started) * 1000))
    return ok


todo = queue.Queue()


def skip_waiting():
    while True:
        try:
            send("skipped", id=todo.get_nowait()["id"])
        except queue.Empty:
            return


def listen():
    for line in from_app:
        m = json.loads(line)
        if m["op"] == "stop":
            skip_waiting()
            if now["busy"]:
                _thread.interrupt_main()
        else:
            todo.put(m)
    os._exit(0)


try:
    space["df"] = helper.table()
except BaseException as e:
    send("failed", message="The table could not be read in Python: %s" % e)
    os._exit(1)
threading.Thread(target=listen, daemon=True).start()
send("ready", rows=space["df"].height)
while True:
    try:
        if not run(todo.get()):
            # as in Jupyter, the cells that were waiting are not run after one that failed
            skip_waiting()
    except KeyboardInterrupt:
        pass

"""The made-up tables the training examples are about. Every value comes from a seeded random draw: none is, or looks like, a real
customer. No table here has the name of a table of the trial, and the trial's requests are never read."""

import csv
import datetime as dt
import random
import re

import pool

TODAY = dt.date(2026, 6, 30)


class Col:
    """One column: its exact name, what kind of thing it holds, and how a person would call it."""

    def __init__(self, name, kind, say, values=None, meaning=None, blanks=False):
        self.name, self.kind, self.say = name, kind, say
        self.values, self.meaning, self.blanks = values or [], meaning or {}, blanks

    def copy(self, name=None):
        return Col(name or self.name, self.kind, [name] if name else self.say, self.values, self.meaning, self.blanks)


class Table:
    def __init__(self, name, thing, cols, rows, shape="data", **more):
        self.name, self.thing, self.cols, self.rows, self.shape = name, thing, cols, rows, shape
        self.style, self.domain = "snake", ""
        self.__dict__.update(more)

    def of(self, *kinds):
        return [c for c in self.cols if c.kind in kinds]

    def col(self, name):
        return next(c for c in self.cols if c.name == name)

    def data(self, col):
        i = [c.name for c in self.cols].index(col.name)
        return [r[i] for r in self.rows]


STYLES = [("snake", 45), ("space", 22), ("camel", 10), ("lower", 13), ("upper", 10)]


def styled(words, style):
    w = words.split()
    return {"snake": "_".join(w), "space": " ".join(w), "camel": "".join(w), "lower": "_".join(w).lower(), "upper": "_".join(w).upper()}[style]


PEOPLE = ["Farhana", "Rafiq", "Sadia", "Jahid", "Nusrat", "Hasan", "Mehedi", "Sharmin", "Arif", "Tania", "Kamal", "Ruma", "Sohel", "Dalia"]
FIRMS = ["Jamuna Paper", "Sonali Knit", "Blue Lagoon", "Atlas Motors", "Bengal Foods", "Hill Tea", "Crown Steel", "Rupsha Traders", "City Pharma", "Lotus Print", "Prime Shoes", "Sun Plastics"]
CITIES = ["Rajshahi", "Barishal", "Comilla", "Rangpur", "Jashore", "Mymensingh", "Feni", "Narayanganj"]
BRANCH_CODES = ["RAJ", "BAR", "COM", "RNG", "JES", "MYM", "FEN", "NAR"]

# kind: id, cat, name, date, due, balance, amount, limit, rate, count, pct
# (words of the column, kind, other ways to say it, values, meanings of codes)
DOMAINS = {
    "deposits": (["Deposits", "Deposit_List", "Deposit Book", "TD_June"], "account", [
        ("Deposit No", "id", ["account number"], "DP", None),
        ("Branch", "cat", ["branch"], BRANCH_CODES, dict(zip(BRANCH_CODES, CITIES))),
        ("Scheme", "cat", ["scheme", "deposit scheme"], ["Fixed Deposit", "Monthly Saver", "Short Notice", "Student Saver", "Pension Scheme"], None),
        ("Holder Type", "cat", ["holder type", "type of holder"], ["Person", "Firm", "Government", "NGO"], None),
        ("State", "cat", ["state", "account state"], ["OPN", "DOR", "CLO", "BLK"], {"OPN": "open", "DOR": "dormant", "CLO": "closed", "BLK": "blocked"}),
        ("Relationship Manager", "name", ["relationship manager", "manager"], PEOPLE, None),
        ("Opening Date", "date", ["opening date", "date it was opened"], (2016, 2025), None),
        ("Expiry Date", "due", ["expiry date", "maturity"], (2026, 2031), None),
        ("Closing Balance", "balance", ["balance", "closing balance"], (20_000, 9_000_000), None),
        ("Interest Rate", "rate", ["interest rate", "rate"], (3, 11), None),
    ]),
    "advances": (["Advances", "Loan_Book", "Credit List", "Lending"], "loan", [
        ("Facility No", "id", ["facility number", "loan number"], "FC", None),
        ("Region", "cat", ["region"], ["Coastal", "Hill", "Metro", "River"], None),
        ("Facility", "cat", ["facility", "kind of facility"], ["Overdraft", "Project Loan", "Trade Finance", "Lease", "Staff Loan"], None),
        ("Sector", "cat", ["sector"], ["Textile", "Farming", "Energy", "Transport", "Retail Trade"], None),
        ("Grade", "cat", ["grade"], ["G1", "G2", "G3", "G4", "G5"], {"G5": "worst", "G1": "best"}),
        ("Sanction Date", "date", ["sanction date"], (2018, 2025), None),
        ("Final Date", "due", ["final date", "date it ends"], (2026, 2033), None),
        ("Credit Limit", "limit", ["limit", "credit limit"], (500_000, 12_000_000), None),
        ("Loan Balance", "balance", ["loan balance", "balance"], (100_000, 10_000_000), None),
        ("Past Due", "amount", ["past due amount"], (0, 400_000), None),
        ("Loan Rate", "rate", ["loan rate", "rate", "interest rate"], (7, 15), None),
        ("Late Days", "count", ["late days", "days late"], (0, 400), None),
    ]),
    "invoices": (["Invoices", "Billing", "Invoice List", "Receivables"], "invoice", [
        ("Invoice No", "id", ["invoice number"], "INV", None),
        ("Client Name", "cat", ["client"], FIRMS[:7], None),
        ("Country", "cat", ["country"], ["Japan", "Germany", "Nepal", "Kenya", "Brazil"], None),
        ("Invoice Date", "date", ["invoice date"], (2026, 2026), None),
        ("Pay By", "due", ["pay-by date"], (2026, 2027), None),
        ("Net Amount", "amount", ["net amount", "amount"], (1_000, 250_000), None),
        ("Tax", "amount", ["tax"], (100, 30_000), None),
        ("Settled", "cat", ["settled flag"], ["Yes", "No"], {"Yes": "settled", "No": "unsettled"}),
        ("Sales Rep", "name", ["sales rep", "rep"], PEOPLE, None),
    ]),
    "orders": (["Orders", "Order_Lines", "Shop Orders", "Web_Orders"], "order", [
        ("Order ID", "id", ["order number", "order id"], "OR", None),
        ("Order Date", "date", ["order date"], (2026, 2026), None),
        ("Store", "cat", ["store", "shop"], ["Banani", "Uttara", "Mirpur", "Dhanmondi"], None),
        ("Item", "cat", ["item"], ["Lamp", "Chair", "Desk", "Shelf", "Rug"], None),
        ("Source", "cat", ["source"], ["App", "Phone", "Walk-in"], None),
        ("Quantity", "count", ["quantity", "number of pieces"], (1, 60), None),
        ("Revenue", "amount", ["revenue"], (2_000, 90_000), None),
        ("Cost", "amount", ["cost"], (1_000, 60_000), None),
        ("Discount", "amount", ["discount"], (0, 5_000), None),
    ]),
    "payroll": (["Payroll", "Staff_Pay", "Employees", "Salary Sheet"], "employee", [
        ("Employee ID", "id", ["employee id", "employee number"], "E", None),
        ("Department", "cat", ["department"], ["Finance", "Operations", "Risk", "Marketing", "Support"], None),
        ("Job Level", "cat", ["job level", "level"], ["Junior", "Senior", "Lead", "Head"], None),
        ("Office", "cat", ["office"], CITIES[:5], None),
        ("Contract", "cat", ["contract type", "contract"], ["PRM", "TMP", "INT"], {"PRM": "permanent", "TMP": "temporary", "INT": "intern"}),
        ("Join Date", "date", ["joining date", "join date"], (2012, 2025), None),
        ("Basic Pay", "amount", ["basic pay", "basic"], (18_000, 160_000), None),
        ("Allowance", "amount", ["allowance", "allowances"], (2_000, 40_000), None),
        ("Deduction", "amount", ["deduction", "deductions"], (500, 15_000), None),
        ("Leave Days", "count", ["leave days"], (0, 30), None),
    ]),
    "stock": (["Stock", "Inventory", "Warehouse Stock", "Items_June"], "item", [
        ("Item Code", "id", ["item code"], "SKU", None),
        ("Warehouse", "cat", ["warehouse"], ["Tongi", "Savar", "Gazipur"], None),
        ("Family", "cat", ["family", "product family"], ["Paint", "Tools", "Pipes", "Wire", "Tiles"], None),
        ("Supplier", "name", ["supplier"], FIRMS, None),
        ("Last Count", "date", ["last count date"], (2025, 2026), None),
        ("On Hand", "count", ["quantity on hand", "pieces on hand"], (0, 900), None),
        ("Reorder Level", "count", ["reorder level"], (20, 300), None),
        ("Unit Cost", "amount", ["unit cost"], (15, 2_400), None),
        ("Stock Value", "amount", ["stock value", "value"], (1_000, 900_000), None),
    ]),
    "treasury": (["Securities", "Bond_Deals", "Treasury Deals", "Placements"], "deal", [
        ("Deal No", "id", ["deal number"], "TR", None),
        ("Instrument", "cat", ["instrument"], ["T-Bill", "T-Bond", "Call Money", "Repo", "Sukuk"], None),
        ("Counterparty", "cat", ["counterparty"], ["Delta Bank", "Apex Bank", "Union Finance", "Metro Bank", "Hill Bank"], None),
        ("Currency", "cat", ["currency"], ["BDT", "USD", "EUR"], None),
        ("Book", "cat", ["book"], ["HTM", "HFT", "AFS"], {"HTM": "held to maturity", "HFT": "held for trading", "AFS": "available for sale"}),
        ("Trade Date", "date", ["trade date"], (2023, 2026), None),
        ("Maturity", "due", ["maturity", "maturity date"], (2026, 2036), None),
        ("Outstanding Balance", "balance", ["outstanding balance", "outstanding"], (1_000_000, 90_000_000), None),
        ("Yield Rate", "rate", ["yield"], (4, 13), None),
    ]),
    "ledger": (["Ledger", "GL_Entries", "Journal", "Postings"], "entry", [
        ("Entry No", "id", ["entry number"], "JV", None),
        ("Posting Date", "date", ["posting date"], (2026, 2026), None),
        ("GL Head", "cat", ["GL head", "head"], ["Salary", "Fuel", "Postage", "Legal Fee", "Insurance"], None),
        ("Cost Centre", "cat", ["cost centre"], ["CC10", "CC20", "CC30", "CC40"], None),
        ("Posted By", "name", ["person who posted it", "poster"], PEOPLE, None),
        ("Debit", "amount", ["debit"], (0, 120_000), None),
        ("Credit", "amount", ["credit"], (0, 120_000), None),
    ]),
    "projects": (["Projects", "Project_List", "Capital Works", "Site_Work"], "project", [
        ("Project Code", "id", ["project code"], "PJ", None),
        ("City", "cat", ["city"], CITIES[2:], None),
        ("Stage", "cat", ["stage"], ["Design", "Tender", "Building", "Handover"], None),
        ("Engineer", "name", ["engineer"], PEOPLE, None),
        ("Start Date", "date", ["start date"], (2022, 2026), None),
        ("End Date", "due", ["end date"], (2026, 2030), None),
        ("Approved Cost", "amount", ["approved cost"], (200_000, 8_000_000), None),
        ("Spent", "amount", ["amount spent", "spending"], (50_000, 7_000_000), None),
        ("Workers", "count", ["number of workers", "workers"], (3, 140), None),
    ]),
    "remittance": (["Remittance", "Transfers", "Inward_Remit", "FX Inflow"], "transfer", [
        ("Transfer ID", "id", ["transfer id"], "RM", None),
        ("From Country", "cat", ["country it came from", "sending country"], ["Oman", "Qatar", "Italy", "Malaysia", "Kuwait"], None),
        ("Exchange House", "cat", ["exchange house"], ["Al Noor", "Swift Pay", "Gulf Express", "Asia Remit"], None),
        ("Pay Mode", "cat", ["pay mode"], ["Account", "Counter", "Wallet"], None),
        ("Received On", "date", ["date received"], (2026, 2026), None),
        ("USD Amount", "amount", ["dollar amount"], (50, 6_000), None),
        ("BDT Amount", "amount", ["taka amount"], (6_000, 730_000), None),
        ("Fee", "amount", ["fee"], (0, 900), None),
    ]),
    "cards": (["Cards", "Card_Portfolio", "Credit Cards"], "card", [
        ("Card Ref", "id", ["card reference"], "CARD", None),
        ("Card Class", "cat", ["card class"], ["Classic", "Gold", "Platinum", "Corporate Card"], None),
        ("Division", "cat", ["division"], ["Dhaka North", "Dhaka South", "Khulna", "Sylhet"], None),
        ("Billing Status", "cat", ["billing status"], ["CUR", "LAT", "STP"], {"CUR": "current", "LAT": "late", "STP": "stopped"}),
        ("Issue Date", "date", ["issue date"], (2019, 2026), None),
        ("Card Limit", "limit", ["card limit", "limit"], (30_000, 900_000), None),
        ("Card Balance", "balance", ["card balance", "balance"], (0, 800_000), None),
        ("Card Rate", "rate", ["card rate", "interest rate"], (15, 25), None),
        ("Swipes", "count", ["number of swipes", "swipes"], (0, 90), None),
    ]),
    "bills": (["Power_Bills", "Meters", "Utility Bills"], "meter", [
        ("Meter No", "id", ["meter number"], "MT", None),
        ("Area", "cat", ["area"], ["Lakeside", "Old Town", "Port", "Garden City"], None),
        ("Tariff", "cat", ["tariff"], ["Home", "Shop", "Factory"], None),
        ("Bill Month", "date", ["bill month"], (2026, 2026), None),
        ("Units Used", "count", ["units used"], (40, 1_900), None),
        ("Bill Amount", "amount", ["bill amount", "bill"], (300, 26_000), None),
        ("Collected", "amount", ["amount collected"], (0, 26_000), None),
    ]),
}


def data_table(rng, domain):
    names, thing, spec = pool.spec(rng) if domain == "pool" else DOMAINS[domain]
    style = rng.choices([s for s, _ in STYLES], [w for _, w in STYLES])[0]
    n = rng.randint(36, 70)
    # the key column, and most of the others, so the same subject does not always look the same
    keep = [c for c in spec if c[1] == "id" or c[1] in ("balance", "rate", "limit") or rng.random() < 0.88]
    if rng.random() < 0.5:
        # another order of the columns, the number of the row still first
        rest = [c for c in keep if c[1] != "id"]
        rng.shuffle(rest)
        keep = [c for c in keep if c[1] == "id"] + rest
    cols, data = [], []
    for words, kind, say, values, meaning in keep:
        values = values or PEOPLE
        blanks = kind == "name" or (kind == "due" and rng.random() < 0.5)
        if kind in ("cat", "name"):
            used = rng.sample(values, min(len(values), rng.randint(3, 6) if kind == "cat" else 4))
            weights = [rng.randint(1, 5) for _ in used]
            # each value at least twice, so a filter on it is never empty
            v = (used * 2 + rng.choices(used, weights, k=n))[:n]
            rng.shuffle(v)
            values = used
        elif kind == "id":
            v = [f"{values}{1000 + i}" for i in range(n)]
        elif kind in ("date", "due"):
            a, b = dt.date(values[0], 1, 1), dt.date(values[1], 12, 28)
            if kind == "date":
                b = min(b, TODAY)
            v = [(a + dt.timedelta(days=rng.randrange((b - a).days))).isoformat() for _ in range(n)]
            if words == "Bill Month":
                v = [x[:8] + "01" for x in v]
        elif kind == "rate":
            v = [f"{rng.randint(values[0] * 4, values[1] * 4) / 4:.2f}" for _ in range(n)]
        elif kind == "count":
            v = [str(rng.randint(*values)) for _ in range(n)]
        elif kind == "limit":
            v = [str(round(rng.uniform(*values), -4)) for _ in range(n)]
        else:
            v = [f"{rng.uniform(*values):.2f}" for _ in range(n)]
        if blanks:
            v = ["" if rng.random() < 0.2 else x for x in v]
            v[0], v[1] = v[0] or (values[0] if kind == "name" else "2027-03-15"), ""
        cols.append(Col(styled(words, style), kind, say, values if kind in ("cat", "name") else None, meaning, blanks))
        data.append(v)
    if rng.random() < 0.5:
        # the first rows, all the model sees, may lack some of the values
        data = [list(c) for c in zip(*sorted(zip(*data), key=lambda r: r[1]))]
    return Table(rng.choice(names), thing, cols, [list(r) for r in zip(*data)], domain=domain, style=style)


def messy_table(rng):
    """A file as it often comes: a group name on its first row only, stray spaces, amounts and dates as text, repeated rows."""
    style = rng.choices([s for s, _ in STYLES], [w for _, w in STYLES])[0]
    order = rng.choices(["Dmy", "Mdy", "Iso"], [6, 2, 1])[0]
    sep, codes = rng.choice(["-", "/", "|", ".", "_"]), rng.sample(BRANCH_CODES, 3)
    group = rng.choice([("Office", CITIES), ("Team", ["Alpha", "Bravo", "Cobra", "Delta"]), ("District", CITIES), ("Section", ["Import", "Export", "Local", "Retail"]), ("Batch Name", ["Red Batch", "Blue Batch", "Green Batch", "White Batch"]), ("Desk", ["Front Desk", "Cash Desk", "Loan Desk", "Trade Desk"])])
    person = rng.choice(["Party", "Supplier Name", "Payee", "Customer Name", "Shop Name", "Beneficiary", "Company"])
    amount, date, code = rng.choice(["Amount", "Value", "Total Taka", "Net Pay", "Sum Paid", "Dr Amount", "Bill Taka"]), rng.choice(["Pay Date", "Entry Date", "Bill Date", "Day", "Cheque Date", "Receipt Day"]), rng.choice(["Ref Code", "File No", "Batch", "Voucher Ref", "Tag", "Long Code"])
    names = [("  " * rng.randint(0, 1)) + n.replace(" ", " " * rng.randint(1, 3)) + (" " * rng.randint(0, 2)) for n in rng.sample(FIRMS, 6)]
    names[0] = " " + names[0].strip().lower() + " "
    groups = rng.sample(group[1], 4)
    n, rows, every = rng.randint(20, 30), [], rng.randint(5, 7)
    parts = rng.randint(2, 3)
    for i in range(n):
        d = dt.date(2026, rng.randint(1, 6), rng.randint(13, 28))
        text = {"Dmy": d.strftime("%d/%m/%Y"), "Mdy": d.strftime("%m/%d/%Y"), "Iso": d.isoformat()}[order]
        rows.append([groups[i // every] if i % every == 0 and i // every < 4 else "", rng.choice(names), sep.join([rng.choice(codes), rng.choice(["A", "B"]), f"{rng.randint(1, 40):02}"][:parts]), f"{rng.uniform(1_000, 90_000):,.2f}", text])
        if i in (4, 11):
            rows.append(["" if i % every else rows[-1][0], *rows[-1][1:]])
    kinds = ["group", "spaced", "code", "numtext", "datetext"]
    says = [[group[0].lower()], [person.lower(), "names"], [code.lower()], [amount.lower()], [date.lower()]]
    cols = [Col(styled(w, style), k, s, groups if k == "group" else None, None, k == "group") for w, k, s in zip([group[0], person, code, amount, date], kinds, says)]
    return Table(rng.choice(["Upload", "Paste_In", "From_CBS", "Old File", "Vouchers"]), "row", cols, rows, "messy", order=order, sep=sep, parts=parts, style=style, as_text=[cols[3].name, cols[4].name])


def wide_table(rng):
    """One number column per period."""
    first, values = rng.choice([("Branch", CITIES), ("Item", ["Lamp", "Chair", "Desk", "Shelf", "Rug"]), ("Team", ["Alpha", "Bravo", "Cobra", "Delta", "Echo"]), ("Division", ["Khulna", "Sylhet", "Rangpur", "Barishal"]), ("Product Line", ["Savings Book", "Car Loan", "Card", "Remit"]), ("Officer Name", PEOPLE), ("Expense Head", ["Rent", "Power", "Travel", "Repairs", "Printing"])])
    heads, period = rng.choice([(["Apr", "May", "Jun"], "month"), (["Jul", "Aug", "Sep", "Oct"], "month"), (["2023", "2024", "2025"], "year"), (["FY23", "FY24", "FY25"], "year"), (["H1", "H2"], "half"), (["Q1", "Q2", "Q3", "Q4"], "quarter"), (["Jan 26", "Feb 26", "Mar 26", "Apr 26"], "month"), (["Plan", "Real"], "figure"), (["Week1", "Week2", "Week3", "Week4"], "week")])
    values = rng.sample(values, min(len(values), rng.randint(4, 6)))
    rows = [[v] + [str(rng.randint(80, 900)) for _ in heads] for v in values]
    cols = [Col(first, "cat", [first.lower()], values)] + [Col(h, "period", [h]) for h in heads]
    return Table(rng.choice(["Targets", "By_Period", "Summary Sheet", "Trend_Table", "Cross Tab", "Side_By_Side"]), first.lower(), cols, rows, "wide", period=period)


def lookup_table(rng, data):
    """The names behind the codes of one column of `data`."""
    c = rng.choice(data.of("cat"))
    key = rng.choice(["Code", "Key", "ID", c.name + "_Code"])
    cols = [Col(key, "key", ["code"]), Col(rng.choice(["Full Name", "Title", "Long_Name"]), "text", ["full name"]), Col(rng.choice(["Head", "Owner", "In_Charge"]), "text", ["head"])]
    rows = [[v, f"{v} {rng.choice(['Unit', 'Group', 'Desk'])}", p] for v, p in zip(c.values, rng.sample(PEOPLE, len(c.values)))]
    name = re.sub(r"\W", "_", c.name) + rng.choice(["_List", "_Master", "s_Info"])
    return Table(name, "row", cols, rows, "lookup", of=c.name, key=key)


def world(rng, domain):
    """The tables of one made-up project."""
    data = data_table(rng, domain)
    out = [data]
    if data.of("cat") and rng.random() < 0.6:
        out.append(lookup_table(rng, data))
    out.append(messy_table(rng))
    out.append(wide_table(rng))
    if rng.random() < 0.4:
        other = data_table(rng, rng.choice([d for d in DOMAINS if d != domain]))
        if other.name != data.name:
            out.append(other)
    rng.shuffle(out)
    return out


def write(folder, tables):
    folder.mkdir(parents=True, exist_ok=True)
    for t in tables:
        with open(folder / f"{t.name}.csv", "w", newline="", encoding="utf-8") as f:
            w = csv.writer(f, lineterminator="\n")
            w.writerow([c.name for c in t.cols])
            w.writerows(t.rows)


def make_worlds(seed, count):
    rng = random.Random(seed)
    names = list(DOMAINS)
    return [world(rng, "pool" if rng.random() < 0.62 else names[i % len(names)]) for i in range(count)]

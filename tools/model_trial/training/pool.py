"""Columns that made-up tables of any subject are put together from (training round 2). The subjects of tables.py come with the same
columns each time, so a model can learn those by heart instead of reading the table in front of it. Drawn from here, hardly any
two tables are alike."""

FLAGS = ["Yes", "No"]

# (words of the column, other ways to say it, values, meanings of codes)
CATS = [
    ("Channel", ["channel"], ["Agent", "Online", "Booth", "Call Centre"], None),
    ("Cluster", ["cluster"], ["CL1", "CL2", "CL3", "CL4", "CL5"], None),
    ("Upazila", ["upazila"], ["Savar", "Ramu", "Sreepur", "Kalihati", "Bhola"], None),
    ("Nature", ["nature"], ["Funded", "Non-funded", "Contingent"], None),
    ("Stage Code", ["stage code", "stage"], ["ST1", "ST2", "ST3"], None),
    ("Loan Class", ["loan class", "class"], ["STD", "SMA", "SS", "DF", "BL"], {"STD": "standard", "SMA": "special mention", "SS": "substandard", "DF": "doubtful", "BL": "bad loss"}),
    ("Customer Group", ["customer group"], ["Individual", "Partnership", "Limited Company", "Trust", "Club"], None),
    ("Wing", ["wing"], ["CBW", "IBW", "OBU"], {"CBW": "conventional", "IBW": "Islamic", "OBU": "offshore"}),
    ("Collateral", ["collateral", "security"], ["Land", "Machinery", "Cash Margin", "Guarantee", "None Held"], None),
    ("Tenure Type", ["tenure type", "tenure"], ["Short Term", "Mid Term", "Long Term"], None),
    ("Work Status", ["work status"], ["WIP", "FIN", "HLD", "CAN"], {"WIP": "in progress", "FIN": "finished", "HLD": "on hold", "CAN": "cancelled"}),
    ("Txn Mode", ["transaction mode", "mode"], ["Cheque", "EFT", "RTGS", "Mobile"], None),
    ("Txn Side", ["transaction side", "side of the entry"], ["DR", "CR"], {"DR": "debit", "CR": "credit"}),
    ("Risk Class", ["risk class", "risk"], ["Low Risk", "Moderate Risk", "High Risk"], None),
    ("Route", ["route"], ["Dhaka-Sylhet", "Dhaka-Khulna", "Coastal Line", "Hill Track"], None),
    ("Vehicle", ["vehicle", "vehicle type"], ["Truck", "Van", "Motorbike", "Pickup"], None),
    ("Shift", ["shift"], ["Morning", "Evening", "Night"], None),
    ("Gender", ["gender"], ["F", "M"], {"F": "female", "M": "male"}),
    ("Course", ["course"], ["Accounting", "Banking Law", "Statistics", "English"], None),
    ("Campus", ["campus"], ["Main Campus", "City Campus", "Lake Campus"], None),
    ("Ward", ["ward"], ["Surgery", "Children", "Maternity", "Eye"], None),
    ("Plan Type", ["plan type", "plan"], ["Basic Plan", "Family Plan", "Premium Plan"], None),
    ("Insurer", ["insurer"], ["Green Delta Co", "Pragati Co", "Reliance Co"], None),
    ("Claim State", ["claim state"], ["NEW", "PAI", "REJ", "REV"], {"NEW": "new", "PAI": "paid", "REJ": "rejected", "REV": "under review"}),
    ("Crop", ["crop"], ["Rice", "Jute", "Potato", "Maize", "Mustard"], None),
    ("Season", ["season"], ["Summer", "Monsoon", "Winter"], None),
    ("Priority", ["priority"], ["P1", "P2", "P3"], {"P1": "urgent", "P3": "low"}),
    ("Ticket Type", ["ticket type"], ["Complaint", "Question", "Request"], None),
    ("Brand", ["brand"], ["Orbit", "Nova", "Zenith", "Pulse"], None),
    ("Material", ["material"], ["Cotton", "Denim", "Silk", "Wool"], None),
    ("Buyer Country", ["buyer country", "country of the buyer"], ["Spain", "Canada", "Poland", "Sweden", "Turkey"], None),
    ("Port", ["port"], ["Chattogram Port", "Mongla Port", "Payra Port"], None),
    ("LC Kind", ["LC kind", "kind of LC"], ["Sight LC", "Usance LC", "Back to Back LC"], None),
    ("Ownership", ["ownership"], ["Public", "Private", "Joint"], None),
    ("Renewed", ["renewed flag"], FLAGS, {"Yes": "renewed", "No": "not renewed"}),
    ("Insured", ["insured flag"], FLAGS, {"Yes": "insured", "No": "not insured"}),
    ("On Hold", ["on-hold flag"], FLAGS, {"Yes": "on hold", "No": "not on hold"}),
    ("Rating", ["rating"], ["AAA", "AA", "A", "BBB", "BB"], None),
    ("Deposit Slab", ["deposit slab", "slab"], ["0-1 Lac", "1-10 Lac", "10-50 Lac", "Above 50 Lac"], None),
    ("Unit Name", ["unit"], ["Unit North", "Unit East", "Unit West"], None),
]
PEOPLE_COLS = [("Officer In Charge", ["officer in charge", "officer"]), ("Assigned To", ["person it is assigned to", "assignee"]), ("Checked By", ["checker"]), ("Doctor", ["doctor"]), ("Driver", ["driver"]), ("Teacher", ["teacher"]), ("Inspector", ["inspector"]), ("Agent Name", ["agent"])]
DATES = [("Booked On", ["booking date"]), ("Settle Date", ["settle date"]), ("Visit Date", ["visit date"]), ("Admission Date", ["admission date"]), ("Ship Date", ["shipping date"]), ("Claim Date", ["claim date"]), ("Raised On", ["date it was raised"]), ("Last Paid", ["last payment date"]), ("Harvest Day", ["harvest date"]), ("Txn Day", ["transaction date"])]
DUES = [("Due Date", ["due date"]), ("Renewal Date", ["renewal date"]), ("Matures On", ["maturity date", "maturity"]), ("Next Review", ["next review date"]), ("Valid Until", ["date it is valid until"])]
AMOUNTS = [("Premium", ["premium"], (1_500, 90_000)), ("Claim Paid", ["claim paid"], (0, 60_000)), ("Fare", ["fare"], (200, 9_000)), ("Fuel Bill", ["fuel bill"], (500, 14_000)), ("Tuition", ["tuition"], (4_000, 70_000)), ("Scholarship", ["scholarship"], (0, 25_000)), ("Export Value", ["export value"], (90_000, 9_000_000)), ("Freight", ["freight"], (2_000, 400_000)), ("Commission", ["commission"], (100, 30_000)), ("Txn Amount", ["transaction amount"], (500, 2_000_000)), ("Charges", ["charges"], (0, 4_000)), ("Recovered", ["amount recovered", "recovery"], (0, 900_000)), ("Written Off", ["amount written off"], (0, 300_000)), ("Wages", ["wages"], (6_000, 80_000)), ("Bonus", ["bonus"], (0, 30_000)), ("Market Price", ["market price"], (90, 14_000)), ("Book Cost", ["book cost"], (80, 12_000)), ("Installment", ["installment"], (1_000, 60_000)), ("Plan Amount", ["plan amount"], (20_000, 3_000_000)), ("Real Amount", ["real amount"], (10_000, 3_000_000))]
COUNTS = [("Trips", ["trips", "number of trips"], (1, 60)), ("Distance Km", ["distance", "kilometres"], (4, 480)), ("Students", ["students", "number of students"], (8, 90)), ("Beds", ["beds"], (2, 40)), ("Bags", ["bags"], (5, 700)), ("Visits", ["visits", "number of visits"], (0, 24)), ("Age", ["age"], (18, 79)), ("Hours", ["hours worked", "hours"], (4, 220)), ("Txn Count", ["number of transactions"], (1, 300)), ("Score", ["score"], (10, 100)), ("Days Open", ["days open"], (0, 180)), ("Cartons", ["cartons"], (1, 900))]
BALANCES = [("Ledger Balance", ["ledger balance", "balance"], (10_000, 20_000_000)), ("Principal", ["principal"], (50_000, 15_000_000)), ("Exposure Amount", ["exposure"], (100_000, 30_000_000)), ("Funds Placed", ["funds placed"], (500_000, 60_000_000)), ("Outstanding Loan", ["outstanding loan"], (40_000, 12_000_000))]
RATES = [("Profit Rate", ["profit rate", "rate"], (3, 12)), ("Lending Rate", ["lending rate", "rate"], (7, 15)), ("Coupon Rate", ["coupon rate", "coupon"], (4, 12)), ("Int Rate Pct", ["interest rate"], (3, 14))]
LIMITS = [("Facility Limit", ["facility limit", "limit"], (200_000, 40_000_000)), ("Max Limit", ["maximum limit", "limit"], (100_000, 20_000_000))]
# (names of the table, what a row is, the number of a row)
THINGS = [(["Policies", "Policy_List", "Cover_Book"], "policy", ("Policy No", ["policy number"], "PL")), (["Trips_Log", "Transport", "Fleet Sheet"], "trip", ("Trip ID", ["trip id"], "TP")), (["Students_List", "Enrolment", "Admissions"], "student", ("Student ID", ["student id"], "ST")), (["Patients", "Ward_List", "Clinic Visits"], "patient", ("Patient No", ["patient number"], "PT")), (["Shipments", "Export_List", "LC Register"], "shipment", ("Shipment No", ["shipment number"], "SH")), (["Tickets", "Service Desk", "Help_Log"], "ticket", ("Ticket No", ["ticket number"], "TK")), (["Farmers", "Crop_Loans", "Agri List"], "farmer", ("Farmer ID", ["farmer id"], "FM")), (["Txn_List", "Day Book", "Transactions"], "transaction", ("Txn No", ["transaction number"], "TX")), (["Portfolio", "Exposure_Sheet", "Customer Book"], "customer", ("Customer ID", ["customer id"], "CU")), (["Assets", "Asset_Register", "Property List"], "asset", ("Asset Code", ["asset code"], "AS")), (["Contracts", "Agreements", "Deal_Sheet"], "contract", ("Contract No", ["contract number"], "CN")), (["Work_Orders", "Jobs", "Site Visits"], "job", ("Job No", ["job number"], "JB"))]


def spec(rng):
    """The columns of one table, in the form of tables.DOMAINS."""
    names, thing, (key, say, start) = rng.choice(THINGS)
    out, used = [(key, "id", say, start, None)], set()
    for words, say, values, meaning in rng.sample(CATS, rng.randint(6, 9)):
        # a value in two columns would leave open which is meant
        if len(out) < 7 and not used & {v.lower() for v in values}:
            used |= {v.lower() for v in values}
            out.append((words, "cat", say, values, meaning))
    if rng.random() < 0.6:
        words, say = rng.choice(PEOPLE_COLS)
        out.append((words, "name", say, None, None))
    out += [(w, "date", say, rng.choice([(2023, 2026), (2025, 2026), (2026, 2026)]), None) for w, say in rng.sample(DATES, rng.choice([1, 1, 2]))]
    if rng.random() < 0.55:
        w, say = rng.choice(DUES)
        out.append((w, "due", say, (2026, 2031), None))
    if rng.random() < 0.55:
        for kind, pool, share in (("balance", BALANCES, 1), ("rate", RATES, 1), ("limit", LIMITS, 0.6)):
            if rng.random() < share:
                w, say, span = rng.choice(pool)
                out.append((w, kind, say, span, None))
        if rng.random() < 0.4:
            w, say = rng.choice([("Book Side", ["book side", "side"]), ("AL Type", ["asset or liability type"]), ("Sheet Side", ["side of the balance sheet"])])
            out.append((w, "cat", say, ["Asset", "Liability"], None))
    amounts, counts = rng.sample(AMOUNTS, rng.randint(2, 4)), rng.sample(COUNTS, rng.choice([1, 1, 2]))
    if rng.random() < 0.5:
        # two columns that something can be worked out from
        pair = rng.choice([p[:2] for p in PAIRS + SUMS + SHARES])
        amounts = [c for c in AMOUNTS if c[0] in pair] + [c for c in amounts if c[0] not in pair][:2]
        counts = [c for c in COUNTS if c[0] in pair] + [c for c in counts if c[0] not in pair][:1]
    out += [(w, "amount", say, span, None) for w, say, span in amounts] + [(w, "count", say, span, None) for w, say, span in counts]
    said = set()
    fit = []
    for c in out:
        # the same words for two columns would leave open which is meant
        ways = [x for x in c[2] if x not in said]
        said |= set(ways)
        fit.append((c[0], c[1], ways, c[3], c[4]))
    return names, thing, fit


# what the names of the columns say by themselves: (the first, the second, names for the new column, how it is said)
PAIRS = [("Tuition", "Scholarship", ["To Pay", "Net Tuition"], "tuition left to pay"), ("Market Price", "Book Cost", ["Gain", "Unrealised Gain"], "gain over the book cost"), ("Plan Amount", "Real Amount", ["Left Over", "Under Plan"], "difference from plan to real"), ("Premium", "Claim Paid", ["Left After Claims", "Premium Net"], "premium left after claims"), ("Facility Limit", "Principal", ["Undrawn", "Free Room"], "unused limit"), ("Max Limit", "Ledger Balance", ["Undrawn", "Free Room"], "unused limit")]
SUMS = [("Wages", "Bonus", ["All Pay", "Pay With Bonus"], "pay with bonus"), ("Fare", "Fuel Bill", ["Trip Cost", "Cost In All"], "fare and fuel together"), ("Txn Amount", "Charges", ["With Charges", "Amount In All"], "amount with charges")]
SHARES = [("Claim Paid", "Premium", ["Claims Pct", "Loss Ratio Pct"], "claims against premium", 100), ("Fuel Bill", "Distance Km", ["Fuel Per Km"], "fuel per kilometre", 1), ("Tuition", "Students", ["Per Student"], "tuition per student", 1), ("Real Amount", "Plan Amount", ["Reached Pct", "Plan Reached"], "part of the plan reached", 100), ("Freight", "Export Value", ["Freight Pct"], "freight against export value", 100), ("Wages", "Hours", ["Pay Per Hour"], "wages per hour", 1), ("Recovered", "Written Off", ["Recovery Pct"], "recovery against what was written off", 100), ("Principal", "Facility Limit", ["Limit Used Pct"], "share of the limit in use", 100)]

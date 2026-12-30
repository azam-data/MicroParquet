"""Run with the pack's own python.exe: uses each library once, so a file the pack left out shows up here.
With --addon, the statistics add-on's libraries too."""
import io, sys

import polars as pl
import numpy as np
import pandas as pd
import pyarrow.dataset, pyarrow.fs, pyarrow.parquet
import matplotlib
matplotlib.use("Agg")
import matplotlib.pyplot as plt
import seaborn as sns
import openpyxl, xlsxwriter

df = pl.DataFrame({"b": ["x", "y", "x"], "v": [1.0, 2.0, 4.0]})
assert pl.from_pandas(df.to_pandas()).equals(df)
buf = io.BytesIO()
pyarrow.parquet.write_table(df.to_arrow(), buf)
assert pl.read_parquet(io.BytesIO(buf.getvalue())).equals(df)
xlsx = io.BytesIO()
df.write_excel(xlsx)
assert openpyxl.load_workbook(io.BytesIO(xlsx.getvalue())).active.max_row == 4
assert np.linalg.solve(np.eye(2), [1, 2]).tolist() == [1, 2]
fig, ax = plt.subplots()
sns.barplot(data=df.to_pandas(), x="b", y="v", ax=ax)
sns.kdeplot(x=df["v"].to_numpy(), ax=ax)
fig.savefig(io.BytesIO(), format="png")

if "--addon" in sys.argv:
    import scipy.stats, scipy.optimize
    import statsmodels.api as sm
    from sklearn.linear_model import LinearRegression
    assert round(float(sm.OLS([1, 2, 3], [1, 2, 3]).fit().params[0]), 6) == 1
    assert round(float(LinearRegression().fit([[1], [2]], [1, 2]).coef_[0]), 6) == 1
print("pack ok")

# Smaller Python pack (30 Dec)

The owner chose "Slim pack plus add-on".

## Chosen
- **Pack:** scipy, statsmodels and scikit-learn (and what only they need) are no longer in it. Tests, type stubs, C headers and sources, link libraries and pyarrow's flight, substrait and S3 parts are left out. 622 MB unpacked / 197 MB zipped becomes 364 MB / 120 MB.
- **Statistics add-on:** `Pivotry-Python-Statistics-Addon-win64.zip` (58 MB), wheels added with Settings, Python packages, "Add from folder". Resolved together with the pack so versions fit. It goes on the release page beside the pack.
- **App check:** eight libraries are required, so a full pack from an earlier release still works. A failed import of an add-on library says how to get it.
- **Kept:** pyarrow (needed for `df.to_pandas()`), pandas, seaborn.

## Not done
- No other language: polars alone is 176 MB, and SQL is already built in.
- The new pack needs this app version or later: version 1.15.0 / 0.2.0 refuses it because it asks for eleven libraries.

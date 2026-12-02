# Optional Offline Map Data Packs (Chart Wave C)

Boundary GeoJSON files are **never compiled into the Pivotry or MicroParquet executable**, keeping the core binary small and fast on 8 GB laptops.

To use offline filled choropleth maps:
1. Copy any `.geojson` pack from this folder (or your own RFC 7946 `FeatureCollection` `.geojson` file, such as detailed Bangladesh 64-district or World country boundaries) into `pivotry_data/map_packs/` (or `portable_data/map_packs/` for MicroParquet) next to the executable.
2. Pivotry discovers all `.geojson` files automatically at runtime via `charts::maps::discover_map_packs`.
3. Any region in your data table that does not match a feature in the GeoJSON pack is reported explicitly—never silently dropped.

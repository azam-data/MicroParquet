# Offline map packs

Both apps come with these maps in their data folder (`pivotry_data/map_packs/` or `portable_data/map_packs/`). They are read from there; nothing is loaded from the internet and nothing is compiled into the program.

| File | Holds | Source and licence |
|---|---|---|
| `bangladesh_divisions.geojson` | 8 divisions | As the districts, joined into divisions |
| `bangladesh_districts.geojson` | 64 districts | Bangladesh Bureau of Statistics and OCHA, through geoBoundaries (gbOpen BGD ADM2). Creative Commons Attribution 3.0 IGO |
| `world_countries.geojson` | 241 countries and territories | Made with Natural Earth (1:50m). Public domain |

The outlines were simplified so that the files stay small. They are for charts, not for measuring or as a statement on any border.

- The filled map and the flow map of "More charts and maps" use them. A region is found by its name, its code or another common name (`aliases` in the file), such as Chittagong for Chattogram or UAE for United Arab Emirates.
- To add a map, copy an RFC 7946 `FeatureCollection` `.geojson` file into the data folder's `map_packs`, or press "Import a map" in the chart. Each region needs a `name`; `code` and `aliases` are optional.
- A name in your table that is not on the map is listed under the chart, with its amount. It is never dropped silently.

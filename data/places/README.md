# Places

| File | What | Where it comes from |
|---|---|---|
| `nepal.json` | The places weather is shown for | Names written by hand; coordinates from GeoNames |
| `world-cities.tsv` | Country, time zone, and its cities, largest first: every city of 100,000 people or more and every capital. `;` between cities, `\|` between spellings of one | [GeoNames](https://www.geonames.org) ([CC BY 4.0](https://creativecommons.org/licenses/by/4.0/)), read through [geonamescache](https://pypi.org/project/geonamescache/) 3.0.2 |
| `world-countries.tsv` | Country code and names, the usual one first | The same, and [Wikidata](https://www.wikidata.org) (CC0) |

The two world lists were made on 29 December 2026 and changed from their
sources in these ways:

- Names are in plain English letters.
- A second spelling is kept only when Wikidata and GeoNames both have it, and no
  other city goes by it.
- A city is left out when another of the same name has ten times its people, so
  "London" is the one in the United Kingdom.

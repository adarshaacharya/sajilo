# Bank deposit rates: source survey

Surveyed 2026-12-21, all 20 commercial (Class A) banks. Every bank fetched
with plain `curl`; none blocked or showed a captcha. All but Himalayan show
rates effective **1 Poush 2083 (16 Dec 2026)**; Himalayan's page carries no
date. "1y FD" is the individual NPR rate for a one-year deposit, "savings" the
normal savings account.

## Per bank

| Bank | Fetch | Kind | Date on source | 1y FD | Savings |
|---|---|---|---|---|---|
| Nepal Bank | `nepalbank.com.np/interest-rate/interest-rates-on-deposits` | HTML table | yes | 2.76 | 2.75 |
| Rastriya Banijya | `rbb.com.np/content/rate-of-interest` → `IR_<BS yyyymmdd>.jpg` | **image only**, Nepali digits | in filename | 3.00 | 2.75 |
| Agricultural Dev. | `adbl.gov.np/en/interest-rate` → newest detail page | HTML table (Next.js SSR) | yes | 2.75 | 2.75 |
| Nabil | `nabilbank.com/interest-rate` | HTML table (Next.js SSR, ~950 KB) | yes | 2.80 | 2.75 |
| NIMB | `nimb.com.np/framework/api/frontend/interest-rate/list` | JSON (structured) | yes, `?date=` history | 3.00 | 2.75 |
| Standard Chartered | `av.sc.com/np/content/docs/np-interest-rate.pdf` | PDF, two columns, stable URL | yes | 2.75 | 2.75 |
| Himalayan | `himalayanbank.com/deposit-products-rate/` | HTML table | **no** | 3.00 | 2.75 |
| Nepal SBI | `nsbl.statebank/interest-rates-deposits` | HTML table (Liferay) | yes | 3.20 | 2.80 |
| Everest | `everestbankltd.com/wp-json/wp/v2/pages?slug=interest-rates-deposit` | WordPress REST | yes | 2.75 | 2.75 |
| NIC Asia | `cms.nicasiabank.com/framework/api/frontend/interest-rate/list` | JSON (structured) | yes, `?date=` history | 2.75 | 2.75 |
| Machhapuchchhre | `public-api.machbank.com/interest-rate/list` | JSON wrapping an HTML table | yes, `?date=` history | 2.80 | 2.75 |
| Kumari | `kumaribank.com/en/interest-rate-deposits` | HTML table (Next.js SSR) | yes | 2.75 | 2.75 |
| Laxmi Sunrise | `laxmisunrise.com/wp-json/wp/v2/pages?slug=interest-rates` | WordPress REST | yes | 3.00 | 2.75 |
| Siddhartha | `siddharthabank.com/interest-rates` | **site down** (placeholder since 2026-12-21) | — | — | — |
| Global IME | `gibl-public-api.gibl.com.np/interest-rate/list` | JSON wrapping an HTML table | yes | 2.76 | 2.75 |
| Citizens | `ctznbank.com/interest-rate` | HTML with `{{slug}}-{{rate;…}}` row markers | yes | 2.90 | 2.75 |
| Prime Commercial | `primebank.com.np/pr1me4dm1n/api/interest_rates/all/1` → JPEG | **image only** | in JSON | 3.00 | 2.76 |
| NMB | `nmb.com.np/en/interest-rate` | HTML table (Next.js SSR) | yes (meta) | 2.75 | 2.75 |
| Prabhu | `prabhubank.com/interest-rates` | HTML with `{{slug}}-{{rate;…}}` row markers | yes | 2.75 | 2.75 |
| Sanima | `cms.sanimabank.com/framework/api/frontend/deposit-interest-rate/list` | JSON (structured) | yes | 2.80 | 2.75 |

## Parser families

| Family | Banks | Notes |
|---|---|---|
| CMS JSON, structured (`/framework/api/frontend/…`) | NIMB, NIC Asia, Sanima | Same backend; field names differ per bank. Sort by `order`. |
| Public API, HTML table in `firstSectionInfoText` (Amnil Tech) | Machhapuchchhre, Global IME (Himalayan's copy is empty today) | One fetcher; table rows still per bank. |
| `{{slug}}-{{rate;rate;min;freq}}` row markers (CodeIgniter CMS) | Citizens, Prabhu (Siddhartha's old site too) | Parse the markers, not the visible cells. |
| WordPress REST | Everest, Laxmi Sunrise | Ignore Laxmi's ticker (stale 2080 base rate). |
| Server-rendered HTML table | Nepal Bank, ADBL, Nabil, Kumari, Nepal SBI, NMB, Himalayan | Match rows by label, not position. |
| PDF | Standard Chartered | Stable URL, ETag; split two columns. |
| Image only | RBB, Prime | OCR (Nepali for RBB) or no machine source. |

Every family ends in the same step: a row label such as "3 months to below 2
years" mapped to a term range. That normaliser is shared core logic, and the
labels must be matched for individual vs institution vs remittance.

## Aggregators

- **Byajdar** (`byajdar.com`): 49 institutions incl. development banks and
  finance companies, checked daily. Vercel bot checkpoint blocks automated
  fetches; CSVs sit behind a lead form. Usable only with their permission.
- **nepsetrading**: all 20 commercial banks via an undocumented API.
- **FENEGOSIDA** (finance companies' association): named by Byajdar as a
  source for finance company rates; not yet checked.
- **Nepal Rastra Bank**: monthly statistics give industry averages only, not
  per bank.

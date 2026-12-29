# Security and privacy

Sajilo is designed to be local-first and account-free.

## What Sajilo sends

Both messages below are on by default. Switching off "Help improve Sajilo" in
Settings › System › Privacy stops them: nothing is read, counted or sent.
The [privacy policy](https://sajilo.fyi/privacy) lists every field.

**Daily count.** At most one per UTC day: the app version, the previous version
after an update, operating system, CPU architecture, the UTC day, days since
the last count (capped at 45), how many times each feature was used, a few
display choices, and a random id the app generates for itself. The id is not
derived from the computer or the person. The service also stores when the count
arrived and an approximate country that Cloudflare derives from the connection.

**Computer specs.** Once per app version, from 0.1.52: total RAM in whole GB,
free disk space as a range, processor name and cores, graphics card name,
computer model, system version, and the app version. This is a separate message
without the random id. It is stored as a count per month, with no id, day, time
or country, in a table that keeps no arrival order, so it cannot be matched to
the daily count.

Neither message contains an account, the computer's name, the user's name, a
serial number, a hardware or disk ID, a MAC address, or anything typed, read or
saved. IP addresses are not stored or logged.

## Rules for contributors

- Do not commit API keys, certificates, provisioning profiles, or local `.env` files.
- Do not log clipboard content, precise location, or personally identifying data.
- Use HTTPS for every remote data source.
- Request location or notification permission only after a user enables the related feature.
- Report security concerns privately to the repository owner rather than opening a public issue.

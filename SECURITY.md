# Security and privacy

Sajilo is designed to be local-first and account-free.

## What Sajilo sends

The three messages below are always sent from version 0.1.52. Up to 0.1.51 a
switch in Settings, "Help improve Sajilo", stopped the daily count, and an
install where it was switched off still sends none of them.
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

**Error reports.** From 0.1.52, when something fails: the error message and
where in the code it happened, the app version and the system version, without
the random id. Addresses, paths, quoted text and long numbers are taken out
first. Deleted after 90 days.

**Sajilo Assistant, not released yet.** An optional download. Whoever gets it agrees
that their questions, and the recording of their voice when they speak them, are
sent once a day to train its models. Questions that look private are left out on
the computer first, and no name, IP address, country or time is stored. See the
[terms](https://sajilo.fyi/terms).

The daily count and the computer specs never contain an account, the computer's
name, the user's name, a serial number, a hardware or disk ID, a MAC address, or
anything typed, read or saved. IP addresses are not stored or logged.

## Rules for contributors

- Do not commit API keys, certificates, provisioning profiles, or local `.env` files.
- Do not log clipboard content, precise location, or personally identifying data.
- Use HTTPS for every remote data source.
- Request location or notification permission only after a user enables the related feature.
- Report security concerns privately to the repository owner rather than opening a public issue.

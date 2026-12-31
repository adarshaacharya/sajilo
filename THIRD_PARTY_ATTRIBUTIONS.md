# Third-party attributions

Sajilo is built for Nepal, and built in Nepal. Almost everything it shows — news, weather, forex, gold and silver, fuel, vegetable prices, rashifal, festival dates — is somebody else's data, gathered from public sources and put in one place. None of it is ours.

**Sajilo does not resell any of this data.** It is free, carries no
advertising, and no subscription sits behind any of it.

**Sajilo is open source.** The code that fetches, parses, and displays every source below is in this repository, for anyone to read, audit, or fork.

## Sources

Sajilo sources its data from:

- **News:** OnlineKhabar, Annapurna Post, Ratopati, Bizkhabar, OnlineKhabar English, The Kathmandu Post, Khabarhub, Ratopati English, and Gorkhapatra, via each publisher's own RSS feed; Kantipur, via the keyless public JSON endpoint its own front end reads.
- **Rashifal:** Hamro Patro
- **Exchange rates:** Nepal Rastra Bank, the country's central bank.
- **Gold and silver rates:** the Federation of Nepal Gold and Silver
Dealers' Association (FENEGOSIDA).
- **Fuel prices:** Nepal Oil Corporation.
- **Vegetable prices:** the Kalimati Fruits and Vegetable Market
Development Board.
- **Weather and air quality:** [Open-Meteo](https://open-meteo.com), licensed [CC BY 4.0](https://open-meteo.com/en/license).
- **Cities of the world:** [GeoNames](https://www.geonames.org), licensed [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/), with other spellings from [Wikidata](https://www.wikidata.org).
- **Government offices:** [GovTech Nepal](https://govtechnepal.com)'s [directory](https://github.com/nirajbhusal/GovTech/tree/main/directory/data) by Niraj Bhusal, used with permission; it reads each office's own website. Searching the Directory by what you need is also his site's idea.
- **Crypto prices:** Data provided by [CoinGecko](https://www.coingecko.com), with [Kraken](https://www.kraken.com)'s public ticker as a backup when CoinGecko is unreachable.
- **Nepali typing:** the most common words of [Nepali Wikipedia](https://ne.wikipedia.org), by its contributors, counted by Sajilo and shared under [CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/); English words from [SCOWL](http://wordlist.aspell.net/), copyright 2000-2019 Kevin Atkinson ([notice](data/typing/SCOWL-COPYRIGHT.txt)). See [data/typing](data/typing/README.md).
- **English words in spoken Nepali:** which Nepali words are never taken for English was counted by Sajilo in the sentences of Google's [Nepali recordings](https://www.openslr.org/54/), copyright 2016, 2017, 2018 Google, Inc., licensed [CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/); the list is shared under the same licence. See [data/letters](data/letters/README.md).
- **Voices that read answers aloud:** Nepali voices made for [Piper](https://github.com/OHF-Voice/piper1-gpl), from [piper-voices](https://huggingface.co/rhasspy/piper-voices).
  - The woman's voice is `ne_NP-google-medium`, trained on Google's [multi-speaker Nepali recordings](https://www.openslr.org/43/), licensed [CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/), from a base voice trained on NVIDIA's [Hi-Fi TTS](https://www.openslr.org/109/) recordings, licensed [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). The sample of it in this repository, `woman.wav`, is one sentence said by that voice and is shared under CC BY-SA 4.0.
  - The man's voice is `ne_NP-chitwan-medium`, trained on [recordings](https://github.com/OHF-Voice/voice-datasets) in the public domain ([CC0](https://creativecommons.org/publicdomain/zero/1.0/)).

## Programs

Sajilo's installer carries a few programs that its assistant runs, each on its own and with its licence beside it, in `engine/licenses/`:

- **[llama.cpp](https://github.com/ggml-org/llama.cpp)**, by its authors, MIT: runs the model.
- **[transcribe.cpp](https://crates.io/crates/transcribe-cpp)**, by its authors, MIT: turns speech into words.
- **[Piper](https://github.com/OHF-Voice/piper1-gpl)**, by the Open Home Foundation, GNU GPL 3 or later: reads answers aloud. It contains [espeak-ng](https://github.com/espeak-ng/espeak-ng), GPL 3 or later, and [Open JTalk](https://open-jtalk.sourceforge.net), BSD. Sajilo starts it as a separate program and holds none of its code. Its source, unchanged, and how it is built: [engine/build.sh](engine/build.sh).
- **[ONNX Runtime](https://github.com/microsoft/onnxruntime)**, by Microsoft, MIT, which Piper uses.

## Thank you

Thank you to every publisher, agency, and open-source maintainer named above for making this data public. Sajilo exists because you did.
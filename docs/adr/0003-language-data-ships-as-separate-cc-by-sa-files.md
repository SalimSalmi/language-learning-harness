# Language data ships as separate CC BY-SA data files

The dictionaries, the tokeniser tables and the starter decks come from CC BY-SA 4.0 sources: CC-CEDICT, English Wiktionary via wiktextract, and wordfreq. An offline script in the repo builds them into one data file per language. Those files ship next to the app, never compiled into it, and a Licences screen credits the sources. Keeping the data separate confines share-alike to the data, not the app code. Not legal advice.

## Considered options

- Raw SUBTLEX-NL is rejected because it is NonCommercial. Raw SUBTLEX-CH is rejected because it has no licence. Both still reach us, with permission, through wordfreq.
- FreeDict nld-eng is rejected: it is GPL and has no gender, plural or POS.

See [Dictionary data sources](https://github.com/SalimSalmi/language-learning-harness/issues/3) and [Starter deck sources](https://github.com/SalimSalmi/language-learning-harness/issues/2).

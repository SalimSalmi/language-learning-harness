-- The Starter deck is now drawn a Word at a time. Languages that imported it whole get their
-- untouched starter Words pruned once (cards::prune_starter), which clears this flag.
ALTER TABLE language_settings RENAME COLUMN starter_imported TO starter_to_prune;

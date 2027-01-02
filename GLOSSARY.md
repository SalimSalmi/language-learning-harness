# Glossary

A desktop app that teaches an English speaker one or more Target languages through flash cards, conversation and a tutor.

## People and languages

**Learner**: The single person using the app. Assumed to already know English.

**Known language**: The language the Learner already speaks. Always English.

**Target language**: A language the Learner is studying. Simplified Chinese or Dutch.

## Flash cards

**Item**:
The thing being learned: a Word or a Sentence in one Target language. Holds the content and the Learner note, and yields Cards.
_Avoid_: Note, entry, flash card

**Word**:
An Item for one lemma (Dutch) or simplified headword (Chinese). A language has at most one Word per lemma; homographs share it.
_Avoid_: Vocab, term

**Sentence**:
An Item for a whole sentence with its English translation.

**Correction**:
A Sentence that came from a grammar mistake the Learner made. It keeps the Learner's original attempt alongside the corrected form.
_Avoid_: Grammar card, fix

**Card**:
One direction of practice for an Item, scheduled on its own. Either a Recognition card or a Production card.
_Avoid_: Flash card (when the direction matters)

**Recognition card**:
A Card that shows the Target language and asks for the English meaning.
_Avoid_: Forward card

**Production card**:
A Card that shows English and asks for the Target language.
_Avoid_: Reverse card, backward card

**Learner note**:
Free text on an Item, shared by both of its Cards. Written by the Learner, or added by the Tutor when helpful; the Learner can edit all of it.
_Avoid_: Note (alone), annotation

**Origin**:
Where an Item came from: the Starter deck, or the Backlog's dictionary, tutor or evaluator. A Starter deck Word clicked before it was drawn is a dictionary Item.
_Avoid_: Source (reserved for review-log sources)

**Deck**:
A Target language's Items that aren't deleted, suspended ones included. "In the deck" means exactly this: a deleted Item can be added or proposed again.
_Avoid_: Collection, library

**Backlog**:
New Items the Learner or an agent added, not yet shown. Served before the Starter deck.

**Starter deck**:
The fallback list of frequent Words, drawn one at a time when the Backlog is empty.

**Suspended**:
An Item the Learner has paused. None of its Cards come due until it's resumed.
_Avoid_: Disabled, archived

## Conversation

**Conversation**:
A saved, resumable chat between the Learner and the Partner about one Scenario. Records the Level it started at.

**Scenario**:
The setting, the Partner's role, the Learner's role and an optional goal for a Conversation, built from a topic.
_Avoid_: Prompt, setup

**Partner**:
The agent the Learner converses with in the Target language.
_Avoid_: Training agent, bot, AI

**Evaluator**:
The agent that reads along with a Conversation, judges the Learner's turns and makes Proposals.

**Coach**:
The agent the Partner calls when a Learner message is badly scrambled or has several errors (even if its meaning can be guessed), or the Learner asks for help. A single small mistake doesn't call it. It writes the Feedback.
_Avoid_: Feedback agent, corrector

**Feedback**:
Out-of-character help from the Coach, shown inline in the Conversation, with a corrected version and a short English explanation.
_Avoid_: Intervention, correction (a Correction is an Item)

**Proposal**:
An Item the Evaluator suggests adding, which the Learner accepts or dismisses.
_Avoid_: Suggestion

**Tutor**:
The agent the Learner asks questions about the language. It can add Items and Learner notes.

## Progress

**Level**:
How advanced the Learner is in one Target language, set by the Learner on that language's native scale: an HSK 3.0 band (1–9) for Chinese, a CEFR level (A1–C2) for Dutch. Agents pitch their language to it.
_Avoid_: Difficulty, proficiency, grade

**Known word**:
A Word the Learner reliably recognises when reading it: its Recognition card has matured (FSRS stability of at least 21 days). Production, Sentences and Corrections don't count, nor do suspended or deleted Items.
_Avoid_: Learned word, mastered word

**Study day**:
A day on which the Learner rated at least one Card or sent at least one Conversation message in a Target language. A day ends at 4 am local time, not midnight.
_Avoid_: Active day

**Streak**:
The run of consecutive Study days in one Target language, up to today. There are no freezes; a run that ended yesterday still counts until today's Study day ends.

**Daily goal**:
How many Card ratings the Learner aims for each day in one Target language. A goal, not a cap: due Cards past it are still shown, and missing it doesn't break the Streak. A day meets it when the Learner reaches it or clears that day's queue ("All done"), since the New card limit can leave too few Cards to reach it. Changing it never re-marks earlier days.
_Avoid_: Daily target, quota

**New card limit**:
The most Cards that may be shown for the first time per day in one Target language.
_Avoid_: New card cap

## Settings

**Provider**:
A service that runs the language models the agents use: OpenAI, Anthropic, Google, OpenRouter, or a local server (Ollama, LM Studio). Set up with a key, or a URL for local servers.
_Avoid_: Backend, vendor

**Default model**:
The Provider and model every agent uses unless the Learner overrides it for that agent.
_Avoid_: Global model

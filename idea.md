I want to create a llm chat application / harness that is targeted at language learning.

Here are some of the things I want to include:
- I want the app to look modern and user friendly
- I want to assume the user already knows english
- I want the first language to learn to be simplified chinese
- I want there to be multiple learning exercises
    - a flash card style spaced repitition, for words and sentences translated backwards and forwards
    - practicing through conversations with a conversation partner
- provide basic connections methods to use any of the popular AI models through api keys or something of similar ease of use
- dictionary lookup
- a tutor to ask questions
- I want to use tauri 2 + rust

# practicing through conversation
In this part I want the user to be able to converse with a training agent.
During this conversation I want a second evaluation agent to read along in the background and analyze the performance of the user to see, which words they know and use correctly, and if there are any grammar mistakes.
It should inteligently deduce is the meaning of the things the training agent says are interpreted correctly by the user. Treat correct and incorrect interpretations as flash card reviews opportunities.
Sentences that have incorrect grammar should have their correct versions added as flash cards.
Any mistakes should be highlighted in line with the correct alternatives.
Conversations should be on a predermined topic, with possibly added context given.

# dictionary
In a conversation a user should be able to click on any words. This should result in a popup with a dictionary, and the ability to add the word as a flash card. If the word is clicked but already included as a flash card, then treat it as a failed flash card review.
During the conversation the conversation partner should, if it if natural to do so, use words from flash cards that are up for review.

# Tutor
A tutor agent should be available for the user to asks question about the language to. The tutor should be able to answer them and also add appropriate content as flash cards based on the question the user asked. Tutor should be able to be poped up while practicing/learning for questions and should be aware of the screen's context, be it the current flash card or an ongoing conversation.

# Flash card practice
Flash cards are added to the database through using the app. Flash cards start with the top 1000 most frequently used words in the language. More flash cards are added by the agents.

Users should be able to get an overview of existing flash cards, and add their own notes to it.

# Progress
Include progress trackers such as how many days in a row the user used the app, how many conversations they had, how many words they know etc.

# Settings
Users should be able to add their api keys from different models or popular providers. they should be able to add multiple keys and switch the model that's being used behind the scenes easily.
Users should be able to set daily review targets.

# Visuals
Should contain the options for a dark and light mode.



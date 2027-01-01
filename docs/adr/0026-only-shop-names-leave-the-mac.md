# Only shop names leave the Mac, for AI to guess their categories

Transactions sent nothing anywhere. A known name, a telling word and a payer's note leave many shops in Not sorted, and AI can say what most of them sell from the name alone. So, once the user turns "Guess categories with AI" on (off at first), and with an AI connection as for any module:

- **What goes out:** the names of shops nobody placed, as read from statements, with long numbers dropped; and the ids and names of the categories, without Family, People and their subcategories, where the user's own names are relatives' and friends'. Never a person or a bank, an amount, a date, an account, a note, a printed row or a name the user gave.
- **What comes back** is another's text: a listed id or "unsure" with a confidence, and only a confident listed one applies.
- **Each shop is asked once**, in batches, after statements are counted. A failure is tried again an hour later.
- **A guess is the last thing that decides** (ADR 0025): after the user, how it was paid, a known name, a word of the name and a word of the note. It is kept apart from the user's choices, says it is a guess, is confirmed or changed by placing the payee, is taken back from Activity, outlives the setting and goes with the module's data.
- A guessed shop paid ₹1,000 or more in all is still listed under "Who is this?" until the user says.

**Cost.** Whether a payee is a shop is Talaria's own reading. Someone who takes payments through a shop's QR code, or trades under their own name, reads as a shop, and that name can go out.

**Considered:** sending amounts and the printed text, which places more but tells the service what was spent, on what and from which account; asking about people too, which sends names of people who never agreed to it and is rarely answerable; letting every answer apply, which hides a wrong category where nobody looks.

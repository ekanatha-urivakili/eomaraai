---
name: req-clarify
description: Ask for clarification instead of guessing. Use when a request is vague, two requirements conflict, or a business, legal, money or scope decision is missing.
---
# Ask for clarification
1. Read `requirements/open-questions.md` and the files that exist. Don't ask what is already answered.
2. Decide what kind of gap it is:
   - A fact you can look up: look it up on the official page, note link and date. Don't ask.
   - A choice only a person can make: ask.
3. Ask at most three questions at a time, most blocking first. For each: the question in plain words, two to four options,
   what each option changes, and your recommendation.
4. Then stop and wait. Do not carry on with an assumed answer to a blocking question.
5. Record each one in `requirements/open-questions.md`:
   - waiting: `- [Q-n] blocking: question` or `- [Q-n] non-blocking: question`
   - done: `- [Q-n] answered: question -> answer (name, date)`
   Write the words exactly like this, in lower case: the checker refuses any other form.
6. If an answer contradicts an earlier one, show both and ask which stands.

Always blocking until answered: what problem it solves, who it is for, which countries they are in, what personal data it holds,
what it may do without a person, budget. Add the domain pack's questions.

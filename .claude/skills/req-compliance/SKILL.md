---
name: req-compliance
description: Work out country rules, licensing, privacy, AI and accessibility limits for any product. Use before committing to a feature that handles personal data, gives advice, moves money, makes decisions about people, or serves another country.
---
# Country and compliance requirements
This produces questions and constraints, not legal advice. Say so in the output.
Output: `requirements/04-compliance.md` with CR ids.
1. Fix the facts first (req-clarify): who uses it, where they live, their age, what data it holds, what it decides or does for them, free or paid.
2. Read `policies/countries.md` for each country where a user lives, then the domain pack. Re-check the official page and note the date.
   Country or field not listed: answer the questions at the top of that file from the regulator's own site.
3. Mark every feature per country: allowed / allowed with conditions / needs authorisation / not allowed / UNKNOWN.
4. Always cover: personal data, children, AI labelling and human review, accessibility, consumer rights, records.
5. UNKNOWN and needs authorisation become blocking questions. Recommend a lawyer before release where money, health, children or decisions about people are involved.

---
name: req-integrations
description: Check a company's API policy and capture integration requirements for any third-party API, data source, app store or AI model. Use when adding or comparing a supplier.
---
# API policy and integration requirements
Output: `requirements/04-integrations.md` with IR ids. Start from `policies/company-apis.md` and the domain pack.
1. **Policy first.** Read the company's current terms and answer, with clause, link and date:
   - Is our use allowed, and is commercial use allowed?
   - Do we need approval, a review or a security assessment first?
   - May we store the data, and for how long? May we show it to others?
   - May the data go to an AI model, or train one?
   - May a program act without a person each time?
   - What happens to us if they change the terms or cut access?
   A "no" removes the feature for that supplier. No answer is UNKNOWN and blocks it.
2. **Then capability**: sign-in and session life, test environment, rate limits, webhooks, history, delay, regions, fees.
3. Write supplier-neutral requirements and list each supplier's limits beside them.
4. Specify behaviour for: expired session, rate limit, unknown result after a timeout, partial result, rejection, duplicate event, outage, API retired.
5. An unofficial or reverse-engineered API is not an option.
No outside API at all? Write one IR line that says so.

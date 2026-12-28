# Company API and platform policies
Checked 28 December 2026. Terms change: read the current ones before you build. Brokers are in `domains/trading/broker-apis.md`, Stripe in `domains/payments.md`.

| Company | What to know | Source |
|---|---|---|
| Google (user data APIs) | Data from sensitive and restricted scopes only for prominent user-facing features. No ads, no selling, no credit decisions. A yearly security assessment may be needed | [Policy](https://developers.google.com/terms/api-services-user-data-policy) |
| Google Workspace APIs | No using user data to create, train or improve AI models, except one user's own personalised model for an approved use | [Policy](https://developers.google.com/workspace/workspace-api-user-data-developer-policy) |
| Slack | For apps offered outside your own organisation: no training a large language model on its data, no bulk export, no lasting copies through the Data Access and Real-Time Search APIs. Selling an app needs its Marketplace or an agreement | [Terms, 10 Oct 2025](https://slack.com/terms-of-service/api) |
| Apple App Store | Clear disclosure and explicit permission before sharing personal data, including with third-party AI (5.1.2). Account deletion inside the app if it has accounts (5.1.1). In-app purchase for digital features (3.1.1) | [Guidelines](https://developer.apple.com/app-store/review/guidelines/) |
| OpenAI | No tailored advice that needs a licence without a licensed professional appropriately involved. No automating high-stakes actions in sensitive areas without human review | [Policy, 17 Dec 2026](https://openai.com/policies/usage-policies/) |
| Anthropic | Not checked: read the Usage Policy | [Legal centre](https://www.anthropic.com/legal) |

## Not checked yet
Google Gemini API, Buffer, Google Play, Meta and WhatsApp, Microsoft, X, LinkedIn, Reddit, GitHub, Shopify, Salesforce, Notion, Zoom, maps and weather providers.
Answer the policy questions in the req-integrations skill before using one.

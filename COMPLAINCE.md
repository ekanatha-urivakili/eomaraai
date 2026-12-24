# Compliance

The file name is spelled as requested. This is an engineering checklist, not legal advice and not a certificate.

| Topic | State in this app | What you still have to do |
|---|---|---|
| Data location | Chats and files stay in a local SQLite file. Cloud models get only the chats you send them. Buffer gets the posts you confirm, Reed your search words, and your mail server the mails of the app, each only after you set it up | Check the terms and data region of each provider before you use personal data |
| Right to access | More, Your data: export | Answer requests from other people if you let them use the app |
| Right to erasure | Deleting a chat, file or account data removes the rows | Delete backups too |
| Record keeping | Audit log of sign-ins, security changes and agent starts, without message text. Each agent run keeps its steps and your decisions | Decide how long to keep it. Nothing is removed by age |
| Human oversight | A person approves each change, command, fetch and external tool call | Name who may approve |
| Security | See SECURITY.md | Review it before you open the app to a network |
| AI literacy | Guide in the app | Train the people who use it at work |

## EU AI Act

- The duty to tell people that they talk to an AI (Article 50(1)) has applied since 2 August 2026. The app names the model on each reply.
- Marking of generated content (Article 50(2)) applies to new systems since the same date. Systems that were on the market before had until 2 December 2026. This app does **not** add a machine-readable mark to generated text or pictures. Add one before you offer it to others in the EU.
- The job search scores listings for the person who searches. Using such scores to select applicants would be a high-risk use, and is not what it is made for.

These dates come from law firm summaries. Check the Official Journal before you rely on them: [Ropes & Gray](https://www.ropesgray.com/en/insights/viewpoints/102nfqm/you-talkin-to-me-operationalising-the-eu-ai-acts-transparency-obligations), [Cuatrecasas](https://www.cuatrecasas.com/en/global/intellectual-property/art/digital-omnibus-ai-has-been-published).

Frameworks used as review input: UK GDPR and EU GDPR, NIST AI RMF, OWASP lists.

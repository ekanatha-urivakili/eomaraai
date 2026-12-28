---
name: req-standards
description: Map requirements to ISO 9001, ISO/IEC 27001, 27701, 42001 and other standards or regulator expectations, and list gaps. Use when someone asks about ISO, certification, audits, WCAG, PCI DSS or regulator readiness.
---
# Standards mapping
1. Start from `policies/standards.md`. Check on iso.org that the edition is still current.
2. Ask which is wanted: good practice, customer assurance, or a certificate. Only the last needs an accredited audit.
3. Add CR lines to `requirements/04-compliance.md` for each gap, with the standard as the source and a BR trace.
4. For each area record: requirement ID, evidence we will keep, owner, gap.
5. Never write "ISO certified", "compliant" or "regulator approved". Say "aligned with" and name the gaps.
6. ISO text is copyrighted: use your own words and clause topics, don't paste the standard.

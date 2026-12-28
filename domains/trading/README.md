# Trading and investing: domain pack (worked example)
Files: [countries.md](countries.md), [broker-apis.md](broker-apis.md), [top-20-apps.md](top-20-apps.md). For FCA topics see the end of this page.

## Ask the user
- Country of residence, markets and asset classes?
- Analysis only, orders they approve one by one, or unattended orders?
- Trading style (long-term, swing, intraday)?
- Will anyone else see its signals or its market data?

## Features that often need a licence or approval
Signals for other people, copying or running trades for them, showing exchange data, selling an algorithm.

## Worst outcomes to put a limit on
- An order sent twice, or resent after an unknown result.
- No limit per order, per day or on losses.
- News or social text triggering an order.
- Trading on stale prices.
Start in read-only and paper mode, and have a person confirm each live order unless compliance has cleared otherwise in writing.

## How to judge correctness
Compare with buy-and-hold. Include fees, taxes, slippage and currency. Test on a period not used to build the rule, with no look-ahead or survivorship bias, and say how many variants were tried. Never state or imply guaranteed returns.

## FCA topics to cover if you serve UK customers
| Topic | Question to answer |
|---|---|
| Permission | Which regulated activities do we carry out? |
| Consumer Duty | Can customers understand it, and does it avoid foreseeable harm? |
| Promotions | Who approves them, and are risks clear and prominent? |
| Accountability | Which senior person answers for the AI and the trading controls? |
| Operational resilience | How long can it be down before customers are harmed? |
| Records | Can we show later why a signal or order happened? |
These rows are prompts, not checked rules.

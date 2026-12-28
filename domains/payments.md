# Payments: starter pack
Checked 28 December 2026. Not legal advice.

## Ask the user
Who holds the money at each moment? Who gives refunds? Subscriptions? Which countries and currencies?

## Rules and policies
| Who | What it says | Status |
|---|---|---|
| PCI DSS | Current version is 4.0.1, published June 2024 | [Read, PCI SSC](https://blog.pcisecuritystandards.org/just-published-pci-dss-v4-0-1) |
| Stripe | Lists prohibited businesses (gambling, funded prop trading, adult content and more) and restricted ones that need approval (lending, investment services, telemedicine, crypto exchanges, selling for third parties and more) | [Read](https://stripe.com/legal/restricted-businesses) |
| Apple | Unlocking digital features inside an iOS app must use in-app purchase (3.1.1). Exceptions vary by country: not checked | [Read](https://developer.apple.com/app-store/review/guidelines/) |
| UK FCA | Holding or moving money for others | Pointer: fca.org.uk, payment services |

## Worst outcomes to put a limit on
Charging twice, refunding twice, storing card numbers, paying the wrong person, a webhook processed twice or faked.
Prefer the payment company's own hosted page so card data never touches your system.

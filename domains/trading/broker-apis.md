# Broker and exchange API policies

Checked 28 December 2026. Terms change: read the current ones before you build. "Not checked" means exactly that.

| Company | A program places orders on your own account | Other people use your app | Show its data to others | Source |
|---|---|---|---|---|
| Trading 212 | **Not allowed** with limited or no human input (cl. 4.2a) | Needs prior written consent (cl. 6.3) | Not allowed (cl. 7.1) | [API terms](https://trading212.com/legal-documentation/API-Terms_EN.pdf) |
| Zerodha (Kite Connect) | API orders need a registered static IP; sign in again each trading day | Write to Zerodha first | Not allowed on external platforms | [FAQ](https://support.zerodha.com/category/trading-and-markets/kite-api/articles/kite-connect-api-faqs) |
| Angel One (SmartAPI) | Static IP. Market and IOC orders not allowed for algos | Provider rules apply, see India | Not checked | [Notice](https://www.angelone.in/news/market-updates/what-s-changing-in-angel-one-s-smartapi-access-from-april-1-2026) |
| Interactive Brokers | Trading API offered; automation terms not checked | Not checked | Not allowed, even with credit. Own trading use only | [Data FAQ](https://www.interactivebrokers.com/docs/market-data/faq) |
| Alpaca | Trading API offered; terms not checked | Needs OAuth and Alpaca's approval; written approval if it earns money | Not checked | [Connect](https://docs.alpaca.markets/us/docs/about-connect-api) |
| eToro (beta) | Allowed on your own account, with rate limits, order caps and back-off | Not on behalf of third parties; listing in its app store needs acceptance | Not allowed | [Terms](https://www.etoro.com/wp-content/uploads/2026/03/Master_eToro_Builders_Economy_Terms_17-Feb-2026-clean_R.pdf) |
| Saxo (OpenAPI) | Allowed for direct clients on their own account | A personal app is for you only | Not checked | [Help page](https://openapi.help.saxo/hc/en-us/articles/4416505486481-Can-I-use-OpenAPI-for-personal-use) |
| tastytrade | Allowed (sec. 13(2)) | Licence is personal; software you don't own needs written approval (sec. 2) | Not allowed (sec. 8) | [API terms](https://assets.tastyworks.com/production/documents/open_api_terms_and_conditions.pdf) |
| Robinhood (US) | Through its agentic accounts. For external agents, trade approval is **off** by default | Not checked | Not checked | [Help page](https://robinhood.com/us/en/support/articles/trading-with-your-agent/) |
| Nasdaq | Not a broker: no retail orders | Not applicable | Licence and fees | [US price list](https://www.nasdaqtrader.com/content/ProductsServices/PriceList/Nasdaq_US_Equities_Price_List_2025_2026_2027.pdf) |

## Notes that change a design
- **Trading 212**: beta, Invest and Stocks ISA accounts only, data not real-time. [Docs](https://docs.trading212.com/api)
- **Zerodha limits** per second: quote 1, historical 3, orders 10, other 10; 400 orders a minute, 5,000 a day. [Docs](https://kite.trade/docs/connect/v3/exceptions/)
- **Interactive Brokers Web API**: 50 requests a second per user, 10 through CP Gateway; over it, HTTP 429 and a 10 minute block. [Docs](https://www.interactivebrokers.com/docs/web-api/trading/usage-and-availability/pacing-limitations)
- **Interactive Brokers data**: no posting to chats or shared drives, no passing on models trained on it. Its supported AI connections are allowed for your own decisions. (Data FAQ above)
- **eToro**: do not train models on its content; delete it within 24 hours if asked. (Terms above)
- **India, API fees a month before tax** (third-party table, checked by its author 13 Oct 2026): Zerodha Rs 500 with data, Groww Rs 499, Dhan data Rs 499, Angel One and Upstox Rs 0. [Table](https://onetradejournal.com/trading-apis/algo-trading-charges)
- **FYERS** turns API market orders into price-protected orders, so the same rule can look different at each Indian broker. [FAQ](https://support.fyers.in/portal/en/kb/articles/what-are-the-new-sebi-rules-for-retail-algo-trading-from-april-01-2026)

## Not checked yet
Schwab, Fidelity, Webull, E*TRADE, Coinbase, Binance, Groww and Upstox terms, Futu/moomoo, Tiger, Trade Republic, XTB, IG.
Answer the policy questions in the req-integrations skill before using one.

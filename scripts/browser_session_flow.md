# Browser-session PAY evidence flow (playwright-assisted, human-run OK)

Purpose: capture member-area deposit rails (the real PAY_BANK / PAY_EWALLET /
PAY_QRIS evidence) from auth-gated judol sites, storing:
  - fullpage screenshot (URL bar via browser chrome / timestamp in filename)
  - structured rails JSON (parsed from DOM <select> or tables)
  - registration identity used (randomized persona — do NOT reuse across sites)

Steps per site:
1. Register dummy account (randomized identity; fields vary per site).
   - Many judol backends skip OTP/email verification entirely.
2. Navigate member deposit page (often /Sub/Sub_Deposit.aspx on ASP.NET kits,
   /deposit or /wallet elsewhere).
3. Extract rails: `select option` labels or table rows via DOM.
4. Screenshot fullpage → data/evidence/<host>-deposit.png
5. Feed rails into pay evidence ledger → claims.json (PAY_BANK / PAY_QRIS / PAY_VA).

Notes:
- Registration data MUST be randomized per-site (detectable patterns = banned).
- Expect cookie/session requiring browser context; curl cannot replicate.
- Screenshot must show URL bar + OS clock to qualify for EVID_* claims.

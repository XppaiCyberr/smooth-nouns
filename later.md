# Later — Smooth Nouns Roadmap & Improvements

Actionable fixes, features, and polish items for `smooth-nouns`.

## 1. Bugs & Edge Cases

- [ ] **Point auto-updater to `XppaiCyberr/smooth-nouns`** (`crates/core/src/release.rs`)
  - Change `REPO` from `"fursonek/smooth"` to `"XppaiCyberr/smooth-nouns"` so in-app updates pull Smooth Nouns releases instead of overwriting with upstream Smooth.
  - Update corresponding URL tests in `crates/core/src/release.rs` and `crates/core/tests/garbage.rs`.
- [ ] **Fix 4th recent proposal card layout overflow** (`crates/shell/src/views/widgets.rs`)
  - Size `Island::Nouns` panel dynamically based on `st.nouns.len()` and clamp with `.min(max)` (e.g. `444.0.min(max)` for 5 proposals instead of fixed `422.0`).
  - Guard with `if a.h < 46.0 { break; }` *before* calling `a.cut_top(46.0)` so the last row is never squished.
- [ ] **Eliminate ENS → hex → ENS flicker on refresh/click** (`crates/shell/src/jobs.rs`, `crates/shell/src/app.rs`)
  - Hydrate already-cached ENS names before the first `link.send(Msg::Nouns(...))` and only send a second update when uncached lookups resolve.
  - Add an in-flight guard / short cooldown when opening the Nouns widget to avoid overlapping fetch threads.
  - Add a cap or TTL for the ENS cache (especially for negative `None` results).
- [ ] **Add offline/error state & retry button** (`crates/shell/src/jobs.rs`, `crates/shell/src/state.rs`, `crates/shell/src/views/widgets.rs`)
  - Track fetch state (`Loading`, `Ready`, `Failed`) instead of silently dropping errors and staying stuck on `"Loading proposals…"` forever.
  - Show an error notice, last-updated timestamp, and a **Retry** button when fetching fails.

## 2. Nouns DAO Features

- [ ] **Prioritize `ACTIVE` proposals on the bar** (`crates/shell/src/views/bar.rs`)
  - Prefer displaying the latest `ACTIVE` proposal (with a status indicator or active count) instead of always showing `st.nouns.first()` when it is `PENDING` or `CANCELLED`.
- [ ] **Richer proposal cards (quorum, abstain, vote bar, time left)** (`crates/core/src/feeds.rs`, `crates/shell/src/jobs.rs`, `crates/shell/src/views/widgets.rs`)
  - Display `abstain_votes` (already parsed in `Proposal`).
  - Query `quorumVotes` and `endBlock` from the subgraph to render a compact For / Against / Abstain progress bar with a quorum marker and approximate time remaining.
- [ ] **Daily Noun auction view**
  - Query `auctions(first: 1, orderBy: startTime, orderDirection: desc)` from the same Goldsky subgraph to show the live Noun ID, current ETH bid, bidder ENS, and countdown.
- [ ] **Opt-in Pill notifications**
  - Pulse the center pill when a new proposal is created or enters `ACTIVE` voting.
- [ ] **Start / Search shortcuts** (`crates/core/src/search.rs`)
  - Support `nouns <id>` and `prop <id>` shortcuts to open `https://nouns.wtf/vote/<id>` or `https://nouns.wtf/noun/<id>`.
- [ ] **Nouns settings under *Settings → Feeds*** (`crates/core/src/config.rs`, `crates/shell/src/views/settings.rs`)
  - Bar display density (noggles only / `#id` / `#id + title`).
  - Preferred governance frontend (`nouns.wtf`, `nouns.camp`, etc.).
  - Custom subgraph endpoint fallback.

## 3. Polish, Privacy & Tests

- [ ] **Update privacy disclosures** (`crates/shell/src/views/settings.rs`, `crates/core/src/pl.txt`, `README.md`)
  - Reflect that `Island::Nouns` is enabled by default and connects to both the Goldsky subgraph and `api.ensideas.com` for ENS reverse resolution.
- [ ] **Snap noggles pixel grid for crisp rendering** (`crates/shell/src/views/bar.rs`)
  - Avoid half-pixel unit sizes (`u = 1.5` at `24×9`) by using integer pixel scaling for the `16×6` noggles mark.
- [ ] **Localization & fuzz tests** (`crates/shell/src/views/widgets.rs`, `crates/core/tests/garbage.rs`)
  - Wrap new UI strings (`"Loading proposals…"`, `"Open nouns.wtf"`, `"Proposer:"`) in `tr(...)`.
  - Add `feeds::nouns_proposals` and `feeds::ens_name` to `network_answers` in `crates/core/tests/garbage.rs`.

## 4. Repository & Release Hygiene

- [ ] **Update `README.md`**
  - Document Smooth Nouns features, add screenshots of the Nouns island/panel, point download links to `XppaiCyberr/smooth-nouns/releases/latest`, and credit upstream `fursonek/smooth`.
- [ ] **Fix `v0.5.1` release notes & verify GitHub Actions**
  - Update the `v0.5.1` GitHub release body with the bullet points from `CHANGELOG.md`.
  - Verify Actions are enabled on the fork so `.github/workflows/ci.yml` and `.github/workflows/release.yml` run automatically.
- [ ] **Enable GitHub Issues & add repository topics**
  - Turn on Issues and add topics (`windows-11`, `rust`, `nouns-dao`, `taskbar`, `bar`).

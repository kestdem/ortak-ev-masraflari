# Ortak Ev Masrafları (EvKasa) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Build a privacy-first, multi-user shared house expense tracker (**EvKasa**) in Rust (WebAssembly) that runs on GitHub Pages, encrypts all sensitive data client-side before storing it in Firebase Realtime Database, and automatically nets ("fitleşme") equal-split roommate expenses on a unified dashboard.

**Architecture:** A pure-Rust frontend compiled to `wasm32-unknown-unknown` with **Leptos (CSR)** and **Trunk**, styled after the `mon-maneg` (ParaFlow) design system. Core domain logic—AES-256-GCM client-side encryption (`src/crypto.rs`) and integer-cent equal-split mutual netting (`src/settlement.rs`)—is isolated from browser/DOM APIs so it runs and passes `cargo test` natively on the host. Firebase Auth and Realtime Database are accessed via a thin `wasm-bindgen` JS-interop layer (`src/firebase.rs`) that only reads/writes encrypted payloads under `houses/{houseId}`.

**Tech Stack:** Rust (`1.100+`), Leptos `0.6` (CSR), Trunk, `aes-gcm` `0.10`, `pbkdf2` `0.12`, `sha2` `0.10`, `base64` `0.22`, `serde` / `serde_json`, `wasm-bindgen`, `js-sys`, `web-sys`, Firebase JS SDK `10.7.1` (Auth + RTDB), GitHub Pages + GitHub Actions.

**Spec:** Brainstorming session decisions (2026-12-04): Account-required membership, unique invite key per house, client-side encrypted DB storage, equal split with automatic mutual netting ("fitleşme") on main dashboard, continuous running ledger with date filter & manual settlement recording, Rust WASM + GitHub Pages deployment.

## Global Constraints

- All monetary calculations MUST use integer minor units (`i64` kuruş/cents, e.g., `100.50 TRY` = `10050`) to prevent floating-point drift; display formatting converts `i64` to decimal strings only at the UI boundary.
- Sensitive fields (`description`, `amount_kurus`, `category_name`, `member_display_name`) MUST NEVER be sent to Firebase RTDB in plaintext; only `{ iv, ciphertext }` base64 envelopes encrypted with the house's AES-256-GCM key are stored.
- Every house member MUST authenticate via Firebase Email/Password Auth before creating or joining a house; no unauthenticated or placeholder members.
- `src/crypto.rs` and `src/settlement.rs` MUST have zero `wasm-bindgen` / `web-sys` dependencies so `cargo test` executes natively without a browser.
- UI MUST support Turkish (`tr`, default) and English (`en`) plus Light/Dark themes, matching `mon-maneg` visual tokens.

## Review Focus

- **Integer remainder on equal split:** Dividing `10000` kuruş (100.00 TL) across 3 roommates leaves `1` kuruş remainder (`3333 * 3 = 9999`); the remainder must be deterministically assigned so total shares equal total paid (`sum(net) == 0`) without creating phantom 1-kuruş debt.
- **Wrong invite key / corrupted ciphertext:** Joining a house with an invalid invite code or decrypting tampered/mismatched data must return a typed `CryptoError` and show a user-facing error toast instead of panicking in WASM.
- **Zero or negative amounts & self-settlements:** Submitting `amount <= 0` or recording a settlement where `from_uid == to_uid` must be rejected by validation before touching Firebase.
- **Member joins after expenses exist:** Equal-split calculations across a filtered date range or after a new member joins must handle the active member list deterministically and never divide by zero when `members.is_empty()`.
- **Multi-currency isolation:** Expenses in different currencies (e.g. `TRY` vs `EUR`) must never be summed or netted together; netting must be grouped per currency code.

---

### Task 1: Workspace Scaffold, Toolchain & Domain Models

**Files:**
- Create: `Cargo.toml`
- Create: `Trunk.toml`
- Create: `src/lib.rs`
- Create: `src/models.rs`

**Interfaces:**
- Produces (`src/models.rs`):
  - `pub struct EncryptedEnvelope { pub iv: String, pub ciphertext: String }`
  - `pub struct HouseMeta { pub id: String, pub salt: String, pub created_by: String, pub created_at: i64 }`
  - `pub struct Member { pub uid: String, pub display_name: String, pub role: MemberRole }`
  - `pub enum MemberRole { Admin, Member }`
  - `pub struct Expense { pub id: String, pub paid_by: String, pub amount_kurus: i64, pub currency: String, pub category: String, pub date: String, pub description: String, pub timestamp: i64 }`
  - `pub struct Settlement { pub id: String, pub from_uid: String, pub to_uid: String, pub amount_kurus: i64, pub currency: String, pub date: String, pub note: String, pub timestamp: i64 }`
  - `pub struct MemberBalance { pub uid: String, pub paid_kurus: i64, pub share_kurus: i64, pub net_kurus: i64 }`
  - `pub struct TransferSuggestion { pub from_uid: String, pub to_uid: String, pub amount_kurus: i64, pub currency: String }`
  - `pub fn parse_amount_to_kurus(input: &str) -> Result<i64, String>`
  - `pub fn format_kurus(kurus: i64, symbol: &str) -> String`

- [ ] **Step 1: Verify WASM target & Trunk installation**

Run: `rustup target add wasm32-unknown-unknown` and `cargo install trunk` (skip `cargo install` if already present).
Expected: `wasm32-unknown-unknown` installed, `trunk --version` exits 0.

- [ ] **Step 2: Create `Cargo.toml` and `Trunk.toml`**

Configure `Cargo.toml` as a `cdylib` + `rlib` crate named `evkasa` with dependencies: `leptos = { version = "0.6", features = ["csr"] }`, `serde = { version = "1", features = ["derive"] }`, `serde_json = "1"`, `aes-gcm = "0.10"`, `pbkdf2 = { version = "0.12", features = ["simple"] }`, `sha2 = "0.10"`, `base64 = "0.22"`, `getrandom = { version = "0.2", features = ["js"] }`, `wasm-bindgen = "0.2"`, `wasm-bindgen-futures = "0.4"`, `js-sys = "0.3"`, `web-sys = { version = "0.3", features = ["Window", "Storage", "Document", "HtmlInputElement"] }`.
Configure `Trunk.toml` with `[build]` `public_url = "./"` so GitHub Pages subpath hosting works cleanly.

- [ ] **Step 3: Write failing unit tests for `parse_amount_to_kurus` and `format_kurus` in `src/models.rs`**

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_valid_decimal_amounts_to_kurus() {
        assert_eq!(parse_amount_to_kurus("125.50"), Ok(12550));
        assert_eq!(parse_amount_to_kurus("100"), Ok(10000));
        assert_eq!(parse_amount_to_kurus("0.05"), Ok(5));
        assert_eq!(parse_amount_to_kurus("125,5"), Ok(12550));
    }

    #[test]
    fn rejects_zero_negative_and_malformed_amounts() {
        assert!(parse_amount_to_kurus("0").is_err());
        assert!(parse_amount_to_kurus("-10").is_err());
        assert!(parse_amount_to_kurus("abc").is_err());
        assert!(parse_amount_to_kurus("10.123").is_err());
    }

    #[test]
    fn formats_kurus_with_sign_and_symbol() {
        assert_eq!(format_kurus(12550, "₺"), "₺125.50");
        assert_eq!(format_kurus(-500, "₺"), "-₺5.00");
        assert_eq!(format_kurus(0, "₺"), "₺0.00");
    }
}
```

- [ ] **Step 4: Run test to verify it fails**

Run: `cargo test --lib models::tests`
Expected: FAIL (module/functions not defined).

- [ ] **Step 5: Implement `src/models.rs` and `src/lib.rs`**

Implement all structs/enums with `#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]` and implement `parse_amount_to_kurus` and `format_kurus` using pure integer arithmetic.

- [ ] **Step 6: Run tests to verify they pass**

Run: `cargo test --lib models::tests`
Expected: PASS (3 passed).

- [ ] **Step 7: Commit**

```bash
git add Cargo.toml Trunk.toml src/lib.rs src/models.rs
git commit -m "chore: scaffold Rust WASM project and core domain models"
```

---

### Task 2: Client-Side E2EE Crypto Module (`src/crypto.rs`)

**Files:**
- Create: `src/crypto.rs`
- Modify: `src/lib.rs` (export `pub mod crypto;`)

**Interfaces:**
- Consumes: `crate::models::EncryptedEnvelope`
- Produces (`src/crypto.rs`):
  - `pub enum CryptoError { InvalidKey, EncryptionFailed, DecryptionFailed, InvalidBase64, InvalidUtf8 }`
  - `pub struct HouseKey([u8; 32]);`
  - `impl HouseKey { pub fn derive_from_invite(invite_code: &str, salt: &str) -> Result<Self, CryptoError> }`
  - `pub fn generate_invite_code() -> String` (format: `EV-XXXX-XXXX`, uppercase alphanumeric excluding ambiguous `0/O/1/I`)
  - `pub fn generate_salt() -> String` (16 random bytes base64-encoded)
  - `pub fn encrypt_json<T: Serialize>(key: &HouseKey, value: &T) -> Result<EncryptedEnvelope, CryptoError>`
  - `pub fn decrypt_json<T: DeserializeOwned>(key: &HouseKey, env: &EncryptedEnvelope) -> Result<T, CryptoError>`

- [ ] **Step 1: Write failing tests in `src/crypto.rs`**

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use serde::{Deserialize, Serialize};

    #[derive(Debug, PartialEq, Serialize, Deserialize)]
    struct SamplePayload {
        description: String,
        amount_kurus: i64,
    }

    #[test]
    fn roundtrip_encrypt_and_decrypt_with_derived_key() {
        let salt = generate_salt();
        let key = HouseKey::derive_from_invite("EV-ABCD-2345", &salt).unwrap();
        let payload = SamplePayload {
            description: "Market alışverişi".into(),
            amount_kurus: 45075,
        };
        let env = encrypt_json(&key, &payload).unwrap();
        assert!(!env.ciphertext.contains("Market"));
        let decoded: SamplePayload = decrypt_json(&key, &env).unwrap();
        assert_eq!(decoded, payload);
    }

    #[test]
    fn wrong_invite_code_fails_decryption() {
        let salt = generate_salt();
        let key1 = HouseKey::derive_from_invite("EV-AAAA-2222", &salt).unwrap();
        let key2 = HouseKey::derive_from_invite("EV-BBBB-3333", &salt).unwrap();
        let env = encrypt_json(&key1, &"gizli veri".to_string()).unwrap();
        assert!(matches!(
            decrypt_json::<String>(&key2, &env),
            Err(CryptoError::DecryptionFailed)
        ));
    }

    #[test]
    fn invite_code_matches_expected_format() {
        let code = generate_invite_code();
        assert!(code.starts_with("EV-"));
        assert_eq!(code.len(), 12);
    }
}
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test --lib crypto::tests`
Expected: FAIL.

- [ ] **Step 3: Implement `src/crypto.rs`**

Use `pbkdf2_hmac::<Sha256>` with `100_000` iterations to derive `[u8; 32]` from `invite_code.trim().to_uppercase()` and `salt.as_bytes()`. Use `Aes256Gcm` with random 12-byte nonce (`getrandom`) per encryption, encoding `iv` and `ciphertext` with `base64::engine::general_purpose::STANDARD`.

- [ ] **Step 4: Run tests to verify they pass**

Run: `cargo test --lib crypto::tests`
Expected: PASS (3 passed).

- [ ] **Step 5: Commit**

```bash
git add src/crypto.rs src/lib.rs
git commit -m "feat: add client-side AES-256-GCM encryption and PBKDF2 key derivation"
```

---

### Task 3: Equal-Split & Mutual Netting ("Fitleşme") Engine (`src/settlement.rs`)

**Files:**
- Create: `src/settlement.rs`
- Modify: `src/lib.rs` (export `pub mod settlement;`)

**Interfaces:**
- Consumes: `crate::models::{Expense, Settlement, Member, MemberBalance, TransferSuggestion}`
- Produces (`src/settlement.rs`):
  - `pub struct CurrencySummary { pub currency: String, pub total_expense_kurus: i64, pub per_person_avg_kurus: i64, pub balances: Vec<MemberBalance>, pub transfers: Vec<TransferSuggestion> }`
  - `pub fn compute_house_summary(members: &[Member], expenses: &[Expense], settlements: &[Settlement]) -> Vec<CurrencySummary>`

- [ ] **Step 1: Write failing tests covering equal split, automatic netting, remainder, settlements, and multi-currency**

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::MemberRole;

    fn m(uid: &str) -> Member {
        Member { uid: uid.into(), display_name: uid.into(), role: MemberRole::Member }
    }

    fn exp(paid_by: &str, amount_kurus: i64, currency: &str) -> Expense {
        Expense {
            id: "e1".into(), paid_by: paid_by.into(), amount_kurus,
            currency: currency.into(), category: "Market".into(),
            date: "2026-12-01".into(), description: "".into(), timestamp: 1,
        }
    }

    #[test]
    fn mutual_expenses_net_out_automatically() {
        let members = vec![m("ali"), m("veli")];
        let expenses = vec![exp("ali", 30000, "TRY"), exp("veli", 10000, "TRY")];
        let summary = compute_house_summary(&members, &expenses, &[]);
        assert_eq!(summary.len(), 1);
        assert_eq!(summary[0].total_expense_kurus, 40000);
        // Ali paid 300, share 200 -> +100; Veli paid 100, share 200 -> -100
        assert_eq!(summary[0].transfers, vec![TransferSuggestion {
            from_uid: "veli".into(), to_uid: "ali".into(),
            amount_kurus: 10000, currency: "TRY".into(),
        }]);
    }

    #[test]
    fn settlement_payment_reduces_debt_to_zero() {
        let members = vec![m("ali"), m("veli")];
        let expenses = vec![exp("ali", 20000, "TRY")];
        let settlements = vec![Settlement {
            id: "s1".into(), from_uid: "veli".into(), to_uid: "ali".into(),
            amount_kurus: 10000, currency: "TRY".into(),
            date: "2026-12-02".into(), note: "Havale".into(), timestamp: 2,
        }];
        let summary = compute_house_summary(&members, &expenses, &settlements);
        assert!(summary[0].transfers.is_empty());
    }

    #[test]
    fn three_way_split_preserves_zero_sum_on_remainder() {
        let members = vec![m("a"), m("b"), m("c")];
        let expenses = vec![exp("a", 10000, "TRY")]; // 100.00 / 3 = 3333 + 1 remainder
        let summary = compute_house_summary(&members, &expenses, &[]);
        let sum_net: i64 = summary[0].balances.iter().map(|b| b.net_kurus).sum();
        assert_eq!(sum_net, 0);
    }

    #[test]
    fn empty_members_returns_empty_without_panic() {
        let summary = compute_house_summary(&[], &[exp("a", 1000, "TRY")], &[]);
        assert!(summary.is_empty());
    }

    #[test]
    fn separates_currencies_without_mixing() {
        let members = vec![m("ali"), m("veli")];
        let expenses = vec![exp("ali", 10000, "TRY"), exp("veli", 5000, "EUR")];
        let summary = compute_house_summary(&members, &expenses, &[]);
        assert_eq!(summary.len(), 2);
    }
}
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test --lib settlement::tests`
Expected: FAIL.

- [ ] **Step 3: Implement `compute_house_summary` in `src/settlement.rs`**

Group expenses and settlements by `currency` (sorted deterministically). For each currency:
1. Return early if `members.is_empty()`.
2. Sort members deterministically by `uid` for remainder assignment (`base = total / n`, first `total % n` members get `base + 1`, with the payer's share adjusted consistently so `sum(net_kurus) == 0`).
3. Apply `Settlement` records: `from_uid` gets `+amount_kurus` (debt paid), `to_uid` gets `-amount_kurus` (debt received).
4. Run greedy two-pointer matching between sorted creditors (`net > 0`) and debtors (`net < 0`) to produce minimal `TransferSuggestion`s.

- [ ] **Step 4: Run tests to verify they pass**

Run: `cargo test --lib settlement::tests`
Expected: PASS (5 passed).

- [ ] **Step 5: Commit**

```bash
git add src/settlement.rs src/lib.rs
git commit -m "feat: implement equal-split and mutual netting (fitlesme) engine"
```

---

### Task 4: Firebase Auth & Encrypted RTDB Bridge (`src/firebase.rs` + `index.html` SDK)

**Files:**
- Create: `index.html`
- Create: `src/firebase.rs`
- Create: `database.rules.json`
- Modify: `src/lib.rs` (export `pub mod firebase;`)

**Interfaces:**
- Consumes: `crate::models::{EncryptedEnvelope, HouseMeta}`, `crate::crypto::{HouseKey, encrypt_json, decrypt_json}`
- Produces (`src/firebase.rs`):
  - `pub struct AuthUser { pub uid: String, pub email: String }`
  - `pub async fn sign_in(email: &str, password: &str) -> Result<AuthUser, String>`
  - `pub async fn sign_up(email: &str, password: &str) -> Result<AuthUser, String>`
  - `pub async fn send_password_reset(email: &str) -> Result<(), String>`
  - `pub async fn sign_out() -> Result<(), String>`
  - `pub fn current_user() -> Option<AuthUser>`
  - `pub async fn create_house(uid: &str, display_name: &str, invite_code: &str) -> Result<(String, HouseKey), String>`
  - `pub async fn join_house(uid: &str, display_name: &str, invite_code: &str) -> Result<(String, HouseKey), String>`
  - `pub async fn fetch_user_house_id(uid: &str) -> Result<Option<String>, String>`
  - `pub async fn push_encrypted_record(house_id: &str, node: &str, record_id: &str, env: &EncryptedEnvelope) -> Result<(), String>`
  - `pub async fn delete_record(house_id: &str, node: &str, record_id: &str) -> Result<(), String>`
  - `pub async fn fetch_encrypted_node(house_id: &str, node: &str) -> Result<Vec<(String, EncryptedEnvelope)>, String>`

- [ ] **Step 1: Create `index.html` with Firebase v10.7.1 compat SDK and `window.evkasaBridge` JS helper**

Include `data-trunk rel="rust"` and `data-trunk rel="css" href="styles.css"`, Google Fonts (`Plus Jakarta Sans`, `Sora`), Chart.js CDN, and a minimal `window.evkasaBridge` object wrapping `firebase.auth()` and `firebase.database()` (lookup by invite hash `inviteIndex/{sha256(inviteCode)} -> houseId` so users can join a house by invite code without listing all houses!).

- [ ] **Step 2: Create `database.rules.json` for Firebase RTDB security**

Enforce:
- `users/$uid`: `.read` and `.write` only when `$uid === auth.uid`
- `inviteIndex/$inviteHash`: `.read` when `auth != null`, `.write` when `!data.exists() && auth != null`
- `houses/$houseId`: `.read` and `.write` only when `auth != null && (data.child('members').child(auth.uid).exists() || !data.exists())`

- [ ] **Step 3: Implement `src/firebase.rs`**

Use `wasm_bindgen` `#[wasm_bindgen]` extern declarations against `window.evkasaBridge`, converting `js_sys::Promise` via `wasm_bindgen_futures::JsFuture`. Hash the invite code with `sha2::Sha256` before querying `inviteIndex/{hash}` so even the invite code is never stored in plaintext in the DB.

- [ ] **Step 4: Verify WASM compilation**

Run: `cargo check --target wasm32-unknown-unknown`
Expected: Compiles with 0 errors.

- [ ] **Step 5: Commit**

```bash
git add index.html database.rules.json src/firebase.rs src/lib.rs
git commit -m "feat: add Firebase Auth/RTDB WASM bridge and security rules"
```

---

### Task 5: Reactive State, i18n, Theme & Styles (`src/state.rs` + `styles.css`)

**Files:**
- Create: `src/state.rs`
- Create: `styles.css`
- Modify: `src/lib.rs` (export `pub mod state;`)

**Interfaces:**
- Consumes: `crate::models::*`, `crate::crypto::HouseKey`, `crate::settlement::{CurrencySummary, compute_house_summary}`
- Produces (`src/state.rs`):
  - `pub enum Lang { Tr, En }`
  - `pub enum Theme { Light, Dark }`
  - `pub struct AppState` (Leptos `RwSignal`s for `user`, `house_id`, `house_key`, `members`, `expenses`, `settlements`, `categories`, `lang`, `theme`, `date_from`, `date_to`, `toast`)
  - `pub fn t<'a>(lang: Lang, tr: &'a str, en: &'a str) -> &'a str`
  - `pub async fn refresh_house_data(state: AppState)` (fetches encrypted `members`, `expenses`, `settlements`, `categories` from Firebase, decrypts with `HouseKey`, updates signals)

- [ ] **Step 1: Write unit test for date-range filtering helper in `src/state.rs`**

Test `filter_by_date_range(date: &str, from: &str, to: &str) -> bool` with empty bounds, inclusive start/end, and out-of-range dates.

- [ ] **Step 2: Run test to verify it fails**

Run: `cargo test --lib state::tests`
Expected: FAIL.

- [ ] **Step 3: Implement `src/state.rs` and `styles.css`**

Port ParaFlow's CSS variables (`--primary`, `--bg`, `--card-bg`, `--text`, `.light-mode`, `.dark-mode`, `.summary-card`, `.modal`, `.toast`, responsive grid) into `styles.css`, adding styles for the **Fitleşme (Netting) Banner & Transfer Pills** and **Member Badges**. Implement `AppState` and `refresh_house_data` in `src/state.rs`.

- [ ] **Step 4: Run tests and WASM check**

Run: `cargo test --lib state::tests` and `cargo check --target wasm32-unknown-unknown`
Expected: PASS & 0 errors.

- [ ] **Step 5: Commit**

```bash
git add src/state.rs styles.css src/lib.rs
git commit -m "feat: add reactive app state, bilingual i18n, and ParaFlow-inspired styles"
```

---

### Task 6: Auth & House Setup UI (`src/ui/auth.rs`, `src/ui/house_setup.rs`)

**Files:**
- Create: `src/ui/mod.rs`
- Create: `src/ui/auth.rs`
- Create: `src/ui/house_setup.rs`
- Modify: `src/lib.rs` (export `pub mod ui;`)

**Interfaces:**
- Consumes: `crate::state::AppState`, `crate::firebase::{sign_in, sign_up, send_password_reset, create_house, join_house}`, `crate::crypto::generate_invite_code`
- Produces:
  - `#[component] pub fn AuthView(state: AppState) -> impl IntoView`
  - `#[component] pub fn HouseSetupView(state: AppState) -> impl IntoView`

- [ ] **Step 1: Implement `src/ui/auth.rs`**

Login / Signup / Password Reset card with theme toggle, language toggle, email & password validation, and error toast feedback.

- [ ] **Step 2: Implement `src/ui/house_setup.rs`**

Two-tab card shown when authenticated user has no `house_id` (or needs to unlock with invite key):
- **Ev Oluştur (Create House):** Display name input + auto-generated `EV-XXXX-XXXX` invite code (with copy button) -> creates house, derives `HouseKey`, stores `HouseKey` in `sessionStorage` / `localStorage` (optional remember).
- **Eve Katıl (Join House):** Display name input + invite code input -> joins house via `inviteIndex`, derives `HouseKey`, verifies decryption of house metadata before entering dashboard.

- [ ] **Step 3: Verify WASM compilation**

Run: `cargo check --target wasm32-unknown-unknown`
Expected: 0 errors.

- [ ] **Step 4: Commit**

```bash
git add src/ui/mod.rs src/ui/auth.rs src/ui/house_setup.rs src/lib.rs
git commit -m "feat: add Auth and House Create/Join UI components"
```

---

### Task 7: Main Dashboard & Modals (`src/ui/dashboard.rs`, `src/ui/modals.rs`, `src/lib.rs` entry)

**Files:**
- Create: `src/ui/dashboard.rs`
- Create: `src/ui/modals.rs`
- Modify: `src/ui/mod.rs`
- Modify: `src/lib.rs` (add `#[wasm_bindgen(start)] pub fn main()`)

**Interfaces:**
- Consumes: `crate::state::*`, `crate::settlement::compute_house_summary`, `crate::firebase::*`, `crate::crypto::encrypt_json`, `crate::models::parse_amount_to_kurus`
- Produces:
  - `#[component] pub fn DashboardView(state: AppState) -> impl IntoView`
  - `#[component] pub fn ModalsView(state: AppState, ...) -> impl IntoView`

- [ ] **Step 1: Implement `src/ui/dashboard.rs`**

Include:
1. Header: Logo (`EvKasa`), Theme toggle, TR/EN toggle, Invite Code badge + Copy button, Logout.
2. **Genel Fitleşme Özeti (Hero Card):** Per-member net balance (`+Alacaklı` / `-Borçlu` / `Fit`) and actionable transfer list (`Veli → Ali: ₺100.00` with a quick **"Fitleş"** button that pre-fills the Settlement modal).
3. Summary Cards: Toplam Ev Harcaması, Kişi Başı Pay, Benim Ödediğim, Net Durumum.
4. Action Buttons: `+ Harcama Ekle` (Kira, Fatura, Ortak Yemek, Dışarıda Hesap, Market, Standart Dışı Alım), `⇄ Fitleşme / Ödeme Kaydet`, `⚙ Ev & Üyeler`.
5. Date Range Filter + Category Breakdown + Recent Transactions & Settlements list (filterable by All / Expenses / Settlements, with delete button).

- [ ] **Step 2: Implement `src/ui/modals.rs`**

- **Add Expense Modal:** Payer dropdown (defaults to current user, allows selecting designated bill/rent payer), Amount (`parse_amount_to_kurus`), Currency (`TRY`, `USD`, `EUR`), Category (preset house categories: `Kira`, `Faturalar`, `Market`, `Ortak Yemek`, `Dışarıda Hesap`, `Ev Eşyası / Ekstra`), Date, Description. Encrypts with `HouseKey` and saves to Firebase.
- **Record Settlement Modal:** From member, To member (`from_uid != to_uid` validated), Amount, Currency, Date, Note. Encrypts and saves.
- **House Settings Modal:** View members & roles (assign/toggle `Admin` / bill-payer badge), copy invite code.

- [ ] **Step 3: Wire root `App` component in `src/lib.rs`**

Mount Leptos `App` to `document.body`, routing between `AuthView`, `HouseSetupView`, and `DashboardView` based on `state.user` and `state.house_key`.

- [ ] **Step 4: Build full WASM bundle with Trunk**

Run: `trunk build`
Expected: `dist/` generated with `index.html`, `.wasm`, `.js`, and `styles.css`, 0 errors.

- [ ] **Step 5: Commit**

```bash
git add src/ui/dashboard.rs src/ui/modals.rs src/ui/mod.rs src/lib.rs
git commit -m "feat: add Dashboard, Fitleşme summary, and Expense/Settlement modals"
```

---

### Task 8: GitHub Pages CI/CD & Documentation

**Files:**
- Create: `.github/workflows/deploy.yml`
- Create: `README.md`

- [ ] **Step 1: Create `.github/workflows/deploy.yml`**

Configure GitHub Actions on `push` to `main`: install Rust + `wasm32-unknown-unknown` target + `trunk`, run `cargo test --lib`, run `trunk build --release`, and deploy `dist/` via `actions/deploy-pages@v4`.

- [ ] **Step 2: Write `README.md`**

Document: EvKasa features, E2EE security model (how `invite_code` + `salt` derives the AES-256-GCM key), Firebase setup (`index.html` config + `database.rules.json`), local development (`trunk serve`), and GitHub Pages deployment.

- [ ] **Step 3: Run full test suite & release build**

Run: `cargo test --lib` and `trunk build --release`
Expected: All unit tests PASS, `dist/` built cleanly.

- [ ] **Step 4: Commit**

```bash
git add .github/workflows/deploy.yml README.md
git commit -m "docs: add GitHub Pages deployment workflow and README"
```

use std::collections::BTreeMap;

use leptos::*;

use crate::firebase::{delete_record, sign_out};
use crate::models::{format_kurus, MemberRole};
use crate::settlement::compute_house_summary;
use crate::state::{
    currency_symbol, filter_by_date_range, refresh_house_data, t, AppState, Lang, Theme,
};
use crate::ui::modals::{ActiveModal, ModalsView};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ListFilter {
    All,
    Expenses,
    Settlements,
}

#[component]
pub fn DashboardView(state: AppState) -> impl IntoView {
    let active_modal = create_rw_signal(ActiveModal::None);
    let list_filter = create_rw_signal(ListFilter::All);

    let member_name = move |uid: &str| -> String {
        state
            .members
            .get()
            .into_iter()
            .find(|m| m.uid == uid)
            .map(|m| m.display_name)
            .unwrap_or_else(|| uid.to_string())
    };

    let filtered_expenses = create_memo(move |_| {
        let from = state.date_from.get();
        let to = state.date_to.get();
        state
            .expenses
            .get()
            .into_iter()
            .filter(|e| filter_by_date_range(&e.date, &from, &to))
            .collect::<Vec<_>>()
    });

    let filtered_settlements = create_memo(move |_| {
        let from = state.date_from.get();
        let to = state.date_to.get();
        state
            .settlements
            .get()
            .into_iter()
            .filter(|s| filter_by_date_range(&s.date, &from, &to))
            .collect::<Vec<_>>()
    });

    let summaries = create_memo(move |_| {
        compute_house_summary(
            &state.members.get(),
            &filtered_expenses.get(),
            &filtered_settlements.get(),
        )
    });

    let copy_invite = move |_| {
        if let Some(code) = state.invite_code.get() {
            if let Some(win) = web_sys::window() {
                let clipboard = win.navigator().clipboard();
                let _ = clipboard.write_text(&code);
                state.notify(
                    t(
                        state.lang.get(),
                        "Davet anahtarı kopyalandı.",
                        "Invite key copied.",
                    ),
                    false,
                );
            }
        }
    };

    let on_logout = move |_| {
        spawn_local(async move {
            let _ = sign_out().await;
            state.user.set(None);
            state.house_key.set(None);
            state.invite_code.set(None);
        });
    };

    let toggle_theme = move |_| {
        let next = match state.theme.get() {
            Theme::Light => Theme::Dark,
            Theme::Dark => Theme::Light,
        };
        state.theme.set(next);
    };

    let toggle_lang = move |_| {
        let next = match state.lang.get() {
            Lang::Tr => Lang::En,
            Lang::En => Lang::Tr,
        };
        state.lang.set(next);
    };

    let on_delete_expense = move |id: String| {
        let Some(hid) = state.house_id.get_untracked() else { return };
        spawn_local(async move {
            if delete_record(&hid, "expenses", &id).await.is_ok() {
                refresh_house_data(state).await;
            }
        });
    };

    let on_delete_settlement = move |id: String| {
        let Some(hid) = state.house_id.get_untracked() else { return };
        spawn_local(async move {
            if delete_record(&hid, "settlements", &id).await.is_ok() {
                refresh_house_data(state).await;
            }
        });
    };

    view! {
        <div>
            <header class="app-header">
                <div class="header-content">
                    <div class="header-logo">
                        <div class="logo-icon-small">"₺"</div>
                        <span class="logo-text-small">"EvKasa"</span>
                    </div>

                    <div class="header-actions">
                        <Show when=move || state.invite_code.get().is_some()>
                            <button type="button" class="invite-pill" on:click=copy_invite>
                                {move || format!("🔑 {}", state.invite_code.get().unwrap_or_default())}
                            </button>
                        </Show>
                        <button type="button" class="icon-btn" on:click=toggle_theme>
                            {move || if state.theme.get() == Theme::Dark { "☀️" } else { "🌙" }}
                        </button>
                        <button type="button" class="icon-btn" on:click=toggle_lang>
                            {move || if state.lang.get() == Lang::Tr { "TR" } else { "EN" }}
                        </button>
                        <button type="button" class="icon-btn" on:click=on_logout>
                            {move || t(state.lang.get(), "Çıkış", "Logout")}
                        </button>
                    </div>
                </div>
            </header>

            <main class="main-content">
                // Hero Card: Genel Fitleşme Özeti
                <section class="fitlesme-hero">
                    <div class="fitlesme-header">
                        <div>
                            <h2>{move || t(state.lang.get(), "Genel Fitleşme Özeti", "House Settlement Overview")}</h2>
                            <p style="font-size: 0.85rem; color: var(--text-muted);">
                                {move || t(
                                    state.lang.get(),
                                    "Tüm harcamalar eşit bölünür; yapılan her ödeme mevcut borçtan otomatik düşer.",
                                    "All expenses are split equally; every payment automatically nets against balances.",
                                )}
                            </p>
                        </div>
                        <button
                            type="button"
                            class="icon-btn"
                            on:click=move |_| spawn_local(refresh_house_data(state))
                        >
                            {move || t(state.lang.get(), "↻ Yenile", "↻ Refresh")}
                        </button>
                    </div>

                    {move || {
                        let list = summaries.get();
                        let lang = state.lang.get();
                        if list.is_empty() {
                            view! {
                                <p style="color: var(--text-muted);">
                                    {t(lang, "Henüz harcama yok. İlk ortak harcamayı ekleyerek başlayın.", "No expenses yet. Add your first shared expense.")}
                                </p>
                            }.into_view()
                        } else {
                            view! {
                                <div style="display: flex; flex-direction: column; gap: 1.25rem;">
                                    <For
                                        each=move || summaries.get()
                                        key=|s| s.currency.clone()
                                        children=move |s| {
                                            let sym = currency_symbol(&s.currency);
                                            let curr = s.currency.clone();
                                            let total_fmt = format_kurus(s.total_expense_kurus, sym);
                                            let avg_fmt = format_kurus(s.per_person_avg_kurus, sym);
                                            let my_uid = state.user.get().map(|u| u.uid).unwrap_or_default();
                                            let my_bal = s.balances.iter().find(|b| b.uid == my_uid).cloned();
                                            let my_paid = my_bal.as_ref().map(|b| format_kurus(b.paid_kurus, sym)).unwrap_or_else(|| format_kurus(0, sym));
                                            let my_net = my_bal.as_ref().map(|b| format_kurus(b.net_kurus, sym)).unwrap_or_else(|| format_kurus(0, sym));

                                            view! {
                                                <div>
                                                    <div class="summary-section" style="margin-bottom: 1rem;">
                                                        <div class="summary-card">
                                                            <div class="summary-icon">"∑"</div>
                                                            <div>
                                                                <div class="summary-label">{format!("{} ({curr})", t(lang, "Toplam Ev Gideri", "Total House Expense"))}</div>
                                                                <div class="summary-amount">{total_fmt}</div>
                                                            </div>
                                                        </div>
                                                        <div class="summary-card">
                                                            <div class="summary-icon">"÷"</div>
                                                            <div>
                                                                <div class="summary-label">{t(lang, "Kişi Başı Pay", "Per Person Share")}</div>
                                                                <div class="summary-amount">{avg_fmt}</div>
                                                            </div>
                                                        </div>
                                                        <div class="summary-card">
                                                            <div class="summary-icon">"↑"</div>
                                                            <div>
                                                                <div class="summary-label">{t(lang, "Benim Ödediğim", "I Paid")}</div>
                                                                <div class="summary-amount">{my_paid}</div>
                                                            </div>
                                                        </div>
                                                        <div class="summary-card">
                                                            <div class="summary-icon">"≈"</div>
                                                            <div>
                                                                <div class="summary-label">{t(lang, "Net Durumum", "My Net Balance")}</div>
                                                                <div class="summary-amount">{my_net}</div>
                                                            </div>
                                                        </div>
                                                    </div>

                                                    <div class="fitlesme-grid">
                                                        {s.balances.iter().map(|b| {
                                                            let m_info = state.members.get().into_iter().find(|m| m.uid == b.uid);
                                                            let name = m_info.as_ref().map(|m| m.display_name.clone()).unwrap_or_else(|| b.uid.clone());
                                                            let is_admin = m_info.as_ref().map(|m| m.role == MemberRole::Admin).unwrap_or(false);
                                                            let net_cls = if b.net_kurus > 0 { "net-positive" } else if b.net_kurus < 0 { "net-negative" } else { "net-zero" };
                                                            let net_label = if b.net_kurus > 0 {
                                                                format!("+{} ({})", format_kurus(b.net_kurus, sym), t(lang, "Alacaklı", "Owed"))
                                                            } else if b.net_kurus < 0 {
                                                                format!("{} ({})", format_kurus(b.net_kurus, sym), t(lang, "Borçlu", "Owes"))
                                                            } else {
                                                                t(lang, "Fit (0.00)", "Settled").to_string()
                                                            };
                                                            view! {
                                                                <div class="member-balance-card">
                                                                    <div class="member-balance-top">
                                                                        <span class="member-name">{name}</span>
                                                                        {is_admin.then(|| view! { <span class="role-badge">"Sorumlu"</span> })}
                                                                    </div>
                                                                    <div style="font-size: 0.8rem; color: var(--text-muted);">
                                                                        {format!("{}: {}", t(lang, "Ödenen", "Paid"), format_kurus(b.paid_kurus, sym))}
                                                                    </div>
                                                                    <div class=net_cls>{net_label}</div>
                                                                </div>
                                                            }
                                                        }).collect_view()}
                                                    </div>

                                                    <div class="transfers-list">
                                                        {if s.transfers.is_empty() {
                                                            view! {
                                                                <div class="transfer-row">
                                                                    <span class="net-positive">{format!("✓ {} ({curr})", t(lang, "Herkes fitleşti!", "Everyone is settled!"))}</span>
                                                                </div>
                                                            }.into_view()
                                                        } else {
                                                            s.transfers.iter().map(|tr| {
                                                                let from_name = member_name(&tr.from_uid);
                                                                let to_name = member_name(&tr.to_uid);
                                                                let amt = format_kurus(tr.amount_kurus, sym);
                                                                let tr_clone = tr.clone();
                                                                let decimal_str = format!("{:.2}", tr.amount_kurus as f64 / 100.0);
                                                                view! {
                                                                    <div class="transfer-row">
                                                                        <span>
                                                                            <strong>{from_name}</strong>
                                                                            " → "
                                                                            <strong>{to_name}</strong>
                                                                            ": "
                                                                            <span class="net-negative">{amt}</span>
                                                                        </span>
                                                                        <button
                                                                            type="button"
                                                                            class="action-btn success"
                                                                            style="padding: 0.35rem 0.75rem; font-size: 0.8rem;"
                                                                            on:click=move |_| active_modal.set(ActiveModal::AddSettlement {
                                                                                from_uid: tr_clone.from_uid.clone(),
                                                                                to_uid: tr_clone.to_uid.clone(),
                                                                                amount_str: decimal_str.clone(),
                                                                                currency: tr_clone.currency.clone(),
                                                                            })
                                                                        >
                                                                            {t(lang, "Fitleş", "Settle")}
                                                                        </button>
                                                                    </div>
                                                                }
                                                            }).collect_view()
                                                        }}
                                                    </div>
                                                </div>
                                            }
                                        }
                                    />
                                </div>
                            }.into_view()
                        }
                    }}
                </section>

                // Action Buttons
                <div class="action-buttons">
                    <button type="button" class="action-btn primary" on:click=move |_| active_modal.set(ActiveModal::AddExpense)>
                        {move || t(state.lang.get(), "+ Harcama Ekle", "+ Add Expense")}
                    </button>
                    <button
                        type="button"
                        class="action-btn success"
                        on:click=move |_| {
                            let members = state.members.get_untracked();
                            let from = members.first().map(|m| m.uid.clone()).unwrap_or_default();
                            let to = members.get(1).map(|m| m.uid.clone()).unwrap_or_default();
                            active_modal.set(ActiveModal::AddSettlement {
                                from_uid: from,
                                to_uid: to,
                                amount_str: String::new(),
                                currency: "TRY".into(),
                            });
                        }
                    >
                        {move || t(state.lang.get(), "⇄ Fitleşme / Ödeme Kaydet", "⇄ Record Settlement")}
                    </button>
                    <button type="button" class="action-btn secondary" on:click=move |_| active_modal.set(ActiveModal::HouseSettings)>
                        {move || t(state.lang.get(), "⚙ Ev & Üyeler", "⚙ House & Members")}
                    </button>
                </div>

                // Category Breakdown
                <section class="section-card">
                    <div class="section-header">
                        <h3>{move || t(state.lang.get(), "Kategori Dağılımı", "Category Breakdown")}</h3>
                        <div class="filter-row">
                            <input
                                type="date"
                                class="date-input"
                                prop:value=move || state.date_from.get()
                                on:input=move |ev| state.date_from.set(event_target_value(&ev))
                            />
                            <span>"-"</span>
                            <input
                                type="date"
                                class="date-input"
                                prop:value=move || state.date_to.get()
                                on:input=move |ev| state.date_to.set(event_target_value(&ev))
                            />
                        </div>
                    </div>
                    <div class="category-bars">
                        {move || {
                            let exps = filtered_expenses.get();
                            if exps.is_empty() {
                                return view! { <p style="color: var(--text-muted); font-size: 0.9rem;">{t(state.lang.get(), "Veri yok.", "No data.")}</p> }.into_view();
                            }
                            let mut by_cat: BTreeMap<String, i64> = BTreeMap::new();
                            let mut total = 0i64;
                            for e in &exps {
                                *by_cat.entry(e.category.clone()).or_insert(0) += e.amount_kurus;
                                total += e.amount_kurus;
                            }
                            let mut rows: Vec<(String, i64)> = by_cat.into_iter().collect();
                            rows.sort_by(|a, b| b.1.cmp(&a.1));
                            rows.into_iter().map(|(cat, amt)| {
                                let pct = if total > 0 { (amt as f64 / total as f64) * 100.0 } else { 0.0 };
                                view! {
                                    <div class="category-bar-row">
                                        <div class="category-bar-label">
                                            <span>{cat}</span>
                                            <span>{format!("{} ({:.0}%)", format_kurus(amt, "₺"), pct)}</span>
                                        </div>
                                        <div class="category-bar-track">
                                            <div class="category-bar-fill" style=format!("width: {pct:.1}%")></div>
                                        </div>
                                    </div>
                                }
                            }).collect_view()
                        }}
                    </div>
                </section>

                // Recent Transactions & Settlements
                <section class="section-card">
                    <div class="section-header">
                        <h3>{move || t(state.lang.get(), "Son İşlemler & Fitleşmeler", "Recent Expenses & Settlements")}</h3>
                        <div class="filter-row">
                            <button
                                type="button"
                                class=move || if list_filter.get() == ListFilter::All { "filter-btn active" } else { "filter-btn" }
                                on:click=move |_| list_filter.set(ListFilter::All)
                            >
                                {move || t(state.lang.get(), "Tümü", "All")}
                            </button>
                            <button
                                type="button"
                                class=move || if list_filter.get() == ListFilter::Expenses { "filter-btn active" } else { "filter-btn" }
                                on:click=move |_| list_filter.set(ListFilter::Expenses)
                            >
                                {move || t(state.lang.get(), "Harcamalar", "Expenses")}
                            </button>
                            <button
                                type="button"
                                class=move || if list_filter.get() == ListFilter::Settlements { "filter-btn active" } else { "filter-btn" }
                                on:click=move |_| list_filter.set(ListFilter::Settlements)
                            >
                                {move || t(state.lang.get(), "Fitleşmeler", "Settlements")}
                            </button>
                        </div>
                    </div>

                    <div class="transactions-list">
                        {move || {
                            let f = list_filter.get();
                            let show_exp = f == ListFilter::All || f == ListFilter::Expenses;
                            let show_set = f == ListFilter::All || f == ListFilter::Settlements;
                            let exps = if show_exp { filtered_expenses.get() } else { Vec::new() };
                            let sets = if show_set { filtered_settlements.get() } else { Vec::new() };

                            view! {
                                <>
                                    {exps.into_iter().map(|e| {
                                        let id = e.id.clone();
                                        let sym = currency_symbol(&e.currency);
                                        let payer = member_name(&e.paid_by);
                                        view! {
                                            <div class="transaction-item">
                                                <div>
                                                    <strong>{e.category}</strong>
                                                    {(!e.description.is_empty()).then(|| view! { <span>{format!(" · {}", e.description)}</span> })}
                                                    <div class="transaction-meta">
                                                        {format!("{} · {} ödedi", e.date, payer)}
                                                    </div>
                                                </div>
                                                <div class="transaction-right">
                                                    <strong>{format_kurus(e.amount_kurus, sym)}</strong>
                                                    <button type="button" class="delete-btn" on:click=move |_| on_delete_expense(id.clone())>"Sil"</button>
                                                </div>
                                            </div>
                                        }
                                    }).collect_view()}
                                    {sets.into_iter().map(|s| {
                                        let id = s.id.clone();
                                        let sym = currency_symbol(&s.currency);
                                        let from_n = member_name(&s.from_uid);
                                        let to_n = member_name(&s.to_uid);
                                        view! {
                                            <div class="transaction-item">
                                                <div>
                                                    <strong class="net-positive">{format!("⇄ {from_n} → {to_n}")}</strong>
                                                    {(!s.note.is_empty()).then(|| view! { <span>{format!(" · {}", s.note)}</span> })}
                                                    <div class="transaction-meta">{s.date}</div>
                                                </div>
                                                <div class="transaction-right">
                                                    <strong class="net-positive">{format_kurus(s.amount_kurus, sym)}</strong>
                                                    <button type="button" class="delete-btn" on:click=move |_| on_delete_settlement(id.clone())>"Sil"</button>
                                                </div>
                                            </div>
                                        }
                                    }).collect_view()}
                                </>
                            }
                        }}
                    </div>
                </section>
            </main>

            <ModalsView state=state active_modal=active_modal />
        </div>
    }
}

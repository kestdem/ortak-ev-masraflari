use leptos::*;

use crate::crypto::encrypt_json;
use crate::firebase::{generate_record_id, push_encrypted_record};
use crate::models::{parse_amount_to_kurus, Expense, Member, MemberRole, Settlement};
use crate::state::{refresh_house_data, t, AppState};

pub fn today_iso() -> String {
    let d = js_sys::Date::new_0();
    let y = d.get_full_year();
    let m = d.get_month() + 1;
    let day = d.get_date();
    format!("{y:04}-{m:02}-{day:02}")
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ActiveModal {
    None,
    AddExpense,
    AddSettlement {
        from_uid: String,
        to_uid: String,
        amount_str: String,
        currency: String,
    },
    HouseSettings,
}

#[component]
pub fn ModalsView(
    state: AppState,
    active_modal: RwSignal<ActiveModal>,
) -> impl IntoView {
    let exp_payer = create_rw_signal(String::new());
    let exp_amount = create_rw_signal(String::new());
    let exp_currency = create_rw_signal("TRY".to_string());
    let exp_category = create_rw_signal("Market".to_string());
    let exp_date = create_rw_signal(today_iso());
    let exp_desc = create_rw_signal(String::new());

    let set_from = create_rw_signal(String::new());
    let set_to = create_rw_signal(String::new());
    let set_amount = create_rw_signal(String::new());
    let set_currency = create_rw_signal("TRY".to_string());
    let set_date = create_rw_signal(today_iso());
    let set_note = create_rw_signal(String::new());

    let busy = create_rw_signal(false);

    create_effect(move |_| match active_modal.get() {
        ActiveModal::AddExpense => {
            if let Some(u) = state.user.get_untracked() {
                exp_payer.set(u.uid);
            }
            exp_amount.set(String::new());
            exp_date.set(today_iso());
            exp_desc.set(String::new());
        }
        ActiveModal::AddSettlement {
            from_uid,
            to_uid,
            amount_str,
            currency,
        } => {
            set_from.set(from_uid);
            set_to.set(to_uid);
            set_amount.set(amount_str);
            set_currency.set(currency);
            set_date.set(today_iso());
            set_note.set(String::new());
        }
        _ => {}
    });

    let save_expense = move |ev: web_sys::SubmitEvent| {
        ev.prevent_default();
        if busy.get() {
            return;
        }
        let lang = state.lang.get();
        let amount_kurus = match parse_amount_to_kurus(&exp_amount.get()) {
            Ok(v) => v,
            Err(e) => {
                state.notify(e, true);
                return;
            }
        };
        let Some(hid) = state.house_id.get_untracked() else { return };
        let Some(key) = state.house_key.get_untracked() else { return };

        let id = generate_record_id(&hid, "expenses");
        let expense = Expense {
            id: id.clone(),
            paid_by: exp_payer.get(),
            amount_kurus,
            currency: exp_currency.get(),
            category: exp_category.get(),
            date: exp_date.get(),
            description: exp_desc.get().trim().to_string(),
            timestamp: js_sys::Date::now() as i64,
        };
        let Ok(env) = encrypt_json(&key, &expense) else {
            state.notify(t(lang, "Şifreleme hatası.", "Encryption failed."), true);
            return;
        };

        busy.set(true);
        spawn_local(async move {
            match push_encrypted_record(&hid, "expenses", &id, &env).await {
                Ok(()) => {
                    active_modal.set(ActiveModal::None);
                    refresh_house_data(state).await;
                    state.notify(t(lang, "Harcama kaydedildi.", "Expense saved."), false);
                }
                Err(e) => state.notify(e, true),
            }
            busy.set(false);
        });
    };

    let save_settlement = move |ev: web_sys::SubmitEvent| {
        ev.prevent_default();
        if busy.get() {
            return;
        }
        let lang = state.lang.get();
        let from_uid = set_from.get();
        let to_uid = set_to.get();
        if from_uid.is_empty() || to_uid.is_empty() || from_uid == to_uid {
            state.notify(
                t(
                    lang,
                    "Ödeyen ve alan kişi farklı olmalıdır.",
                    "Payer and receiver must be different.",
                ),
                true,
            );
            return;
        }
        let amount_kurus = match parse_amount_to_kurus(&set_amount.get()) {
            Ok(v) => v,
            Err(e) => {
                state.notify(e, true);
                return;
            }
        };
        let Some(hid) = state.house_id.get_untracked() else { return };
        let Some(key) = state.house_key.get_untracked() else { return };

        let id = generate_record_id(&hid, "settlements");
        let settlement = Settlement {
            id: id.clone(),
            from_uid,
            to_uid,
            amount_kurus,
            currency: set_currency.get(),
            date: set_date.get(),
            note: set_note.get().trim().to_string(),
            timestamp: js_sys::Date::now() as i64,
        };
        let Ok(env) = encrypt_json(&key, &settlement) else {
            state.notify(t(lang, "Şifreleme hatası.", "Encryption failed."), true);
            return;
        };

        busy.set(true);
        spawn_local(async move {
            match push_encrypted_record(&hid, "settlements", &id, &env).await {
                Ok(()) => {
                    active_modal.set(ActiveModal::None);
                    refresh_house_data(state).await;
                    state.notify(t(lang, "Fitleşme kaydedildi.", "Settlement saved."), false);
                }
                Err(e) => state.notify(e, true),
            }
            busy.set(false);
        });
    };

    let toggle_member_role = move |member: Member| {
        let Some(hid) = state.house_id.get_untracked() else { return };
        let Some(key) = state.house_key.get_untracked() else { return };
        let updated = Member {
            role: match member.role {
                MemberRole::Admin => MemberRole::Member,
                MemberRole::Member => MemberRole::Admin,
            },
            ..member
        };
        let uid = updated.uid.clone();
        if let Ok(env) = encrypt_json(&key, &updated) {
            spawn_local(async move {
                if push_encrypted_record(&hid, "members", &uid, &env)
                    .await
                    .is_ok()
                {
                    refresh_house_data(state).await;
                }
            });
        }
    };

    view! {
        <Show when=move || active_modal.get() != ActiveModal::None>
            <div class="modal-backdrop" on:click=move |_| active_modal.set(ActiveModal::None)>
                <div class="modal-card" on:click=move |ev| ev.stop_propagation()>
                    {move || match active_modal.get() {
                        ActiveModal::None => view! {}.into_view(),
                        ActiveModal::AddExpense => view! {
                            <div>
                                <div class="modal-header">
                                    <h3>{move || t(state.lang.get(), "Ortak Harcama Ekle", "Add Shared Expense")}</h3>
                                    <button type="button" class="icon-btn" on:click=move |_| active_modal.set(ActiveModal::None)>"×"</button>
                                </div>
                                <form on:submit=save_expense>
                                    <div class="input-group">
                                        <label>{move || t(state.lang.get(), "Ödeyen Kişi", "Paid By")}</label>
                                        <select
                                            prop:value=move || exp_payer.get()
                                            on:change=move |ev| exp_payer.set(event_target_value(&ev))
                                        >
                                            <For
                                                each=move || state.members.get()
                                                key=|m| m.uid.clone()
                                                children=move |m| {
                                                    let uid = m.uid.clone();
                                                    view! { <option value=uid>{m.display_name}</option> }
                                                }
                                            />
                                        </select>
                                    </div>
                                    <div class="input-group">
                                        <label>{move || t(state.lang.get(), "Tutar", "Amount")}</label>
                                        <input
                                            type="text"
                                            placeholder="0.00"
                                            prop:value=move || exp_amount.get()
                                            on:input=move |ev| exp_amount.set(event_target_value(&ev))
                                            required
                                        />
                                    </div>
                                    <div class="input-group">
                                        <label>{move || t(state.lang.get(), "Para Birimi", "Currency")}</label>
                                        <select
                                            prop:value=move || exp_currency.get()
                                            on:change=move |ev| exp_currency.set(event_target_value(&ev))
                                        >
                                            <option value="TRY">"₺ TRY"</option>
                                            <option value="USD">"$ USD"</option>
                                            <option value="EUR">"€ EUR"</option>
                                            <option value="GBP">"£ GBP"</option>
                                        </select>
                                    </div>
                                    <div class="input-group">
                                        <label>{move || t(state.lang.get(), "Kategori", "Category")}</label>
                                        <select
                                            prop:value=move || exp_category.get()
                                            on:change=move |ev| exp_category.set(event_target_value(&ev))
                                        >
                                            <option value="Kira">"Kira / Rent"</option>
                                            <option value="Faturalar">"Faturalar / Bills"</option>
                                            <option value="Market">"Market / Groceries"</option>
                                            <option value="Ortak Yemek">"Ortak Yemek / Home Meal"</option>
                                            <option value="Dışarıda Hesap">"Dışarıda Hesap / Eating Out"</option>
                                            <option value="Ev Eşyası / Ekstra">"Ev Eşyası / Ekstra"</option>
                                        </select>
                                    </div>
                                    <div class="input-group">
                                        <label>{move || t(state.lang.get(), "Tarih", "Date")}</label>
                                        <input
                                            type="date"
                                            prop:value=move || exp_date.get()
                                            on:input=move |ev| exp_date.set(event_target_value(&ev))
                                            required
                                        />
                                    </div>
                                    <div class="input-group">
                                        <label>{move || t(state.lang.get(), "Açıklama", "Description")}</label>
                                        <input
                                            type="text"
                                            placeholder="..."
                                            prop:value=move || exp_desc.get()
                                            on:input=move |ev| exp_desc.set(event_target_value(&ev))
                                        />
                                    </div>
                                    <button type="submit" class="primary-btn" disabled=move || busy.get()>
                                        {move || t(state.lang.get(), "Şifrele ve Kaydet", "Encrypt & Save")}
                                    </button>
                                </form>
                            </div>
                        }.into_view(),
                        ActiveModal::AddSettlement { .. } => view! {
                            <div>
                                <div class="modal-header">
                                    <h3>{move || t(state.lang.get(), "Fitleşme / Ödeme Kaydet", "Record Settlement")}</h3>
                                    <button type="button" class="icon-btn" on:click=move |_| active_modal.set(ActiveModal::None)>"×"</button>
                                </div>
                                <form on:submit=save_settlement>
                                    <div class="input-group">
                                        <label>{move || t(state.lang.get(), "Ödeyen", "From")}</label>
                                        <select
                                            prop:value=move || set_from.get()
                                            on:change=move |ev| set_from.set(event_target_value(&ev))
                                        >
                                            <For
                                                each=move || state.members.get()
                                                key=|m| m.uid.clone()
                                                children=move |m| {
                                                    let uid = m.uid.clone();
                                                    view! { <option value=uid>{m.display_name}</option> }
                                                }
                                            />
                                        </select>
                                    </div>
                                    <div class="input-group">
                                        <label>{move || t(state.lang.get(), "Alan", "To")}</label>
                                        <select
                                            prop:value=move || set_to.get()
                                            on:change=move |ev| set_to.set(event_target_value(&ev))
                                        >
                                            <For
                                                each=move || state.members.get()
                                                key=|m| m.uid.clone()
                                                children=move |m| {
                                                    let uid = m.uid.clone();
                                                    view! { <option value=uid>{m.display_name}</option> }
                                                }
                                            />
                                        </select>
                                    </div>
                                    <div class="input-group">
                                        <label>{move || t(state.lang.get(), "Tutar", "Amount")}</label>
                                        <input
                                            type="text"
                                            placeholder="0.00"
                                            prop:value=move || set_amount.get()
                                            on:input=move |ev| set_amount.set(event_target_value(&ev))
                                            required
                                        />
                                    </div>
                                    <div class="input-group">
                                        <label>{move || t(state.lang.get(), "Para Birimi", "Currency")}</label>
                                        <select
                                            prop:value=move || set_currency.get()
                                            on:change=move |ev| set_currency.set(event_target_value(&ev))
                                        >
                                            <option value="TRY">"₺ TRY"</option>
                                            <option value="USD">"$ USD"</option>
                                            <option value="EUR">"€ EUR"</option>
                                            <option value="GBP">"£ GBP"</option>
                                        </select>
                                    </div>
                                    <div class="input-group">
                                        <label>{move || t(state.lang.get(), "Tarih", "Date")}</label>
                                        <input
                                            type="date"
                                            prop:value=move || set_date.get()
                                            on:input=move |ev| set_date.set(event_target_value(&ev))
                                            required
                                        />
                                    </div>
                                    <div class="input-group">
                                        <label>{move || t(state.lang.get(), "Not", "Note")}</label>
                                        <input
                                            type="text"
                                            placeholder="Havale / Nakit"
                                            prop:value=move || set_note.get()
                                            on:input=move |ev| set_note.set(event_target_value(&ev))
                                        />
                                    </div>
                                    <button type="submit" class="primary-btn" disabled=move || busy.get()>
                                        {move || t(state.lang.get(), "Ödemeyi Kaydet", "Save Settlement")}
                                    </button>
                                </form>
                            </div>
                        }.into_view(),
                        ActiveModal::HouseSettings => view! {
                            <div>
                                <div class="modal-header">
                                    <h3>{move || t(state.lang.get(), "Ev Üyeleri & Sorumlu Seçimi", "House Members & Payer Role")}</h3>
                                    <button type="button" class="icon-btn" on:click=move |_| active_modal.set(ActiveModal::None)>"×"</button>
                                </div>
                                <p style="font-size: 0.85rem; color: var(--text-muted); margin-bottom: 1rem;">
                                    {move || t(
                                        state.lang.get(),
                                        "Kira ve fatura ödemelerini takip eden sorumlu kişiyi buradan işaretleyebilirsiniz.",
                                        "Designate the bill/rent payer role among house members.",
                                    )}
                                </p>
                                <div class="transactions-list">
                                    <For
                                        each=move || state.members.get()
                                        key=|m| m.uid.clone()
                                        children=move |m| {
                                            let m_clone = m.clone();
                                            let is_admin = m.role == MemberRole::Admin;
                                            view! {
                                                <div class="transaction-item">
                                                    <div>
                                                        <strong>{m.display_name}</strong>
                                                        <span class="role-badge" style="margin-left: 0.5rem;">
                                                            {if is_admin { "Fatura/Kira Sorumlusu" } else { "Üye" }}
                                                        </span>
                                                    </div>
                                                    <button
                                                        type="button"
                                                        class="icon-btn"
                                                        on:click=move |_| toggle_member_role(m_clone.clone())
                                                    >
                                                        {if is_admin { "Üye Yap" } else { "Sorumlu Yap" }}
                                                    </button>
                                                </div>
                                            }
                                        }
                                    />
                                </div>
                            </div>
                        }.into_view(),
                    }}
                </div>
            </div>
        </Show>
    }
}

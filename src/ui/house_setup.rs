use leptos::*;

use crate::crypto::generate_invite_code;
use crate::firebase::{create_house, join_house, sign_out, unlock_house_with_invite};
use crate::state::{refresh_house_data, t, AppState};

#[component]
pub fn HouseSetupView(state: AppState) -> impl IntoView {
    let existing_house_id = move || state.house_id.get();
    let is_join_tab = create_rw_signal(false);
    let display_name = create_rw_signal(String::new());
    let created_invite = create_rw_signal(generate_invite_code());
    let join_invite = create_rw_signal(String::new());
    let busy = create_rw_signal(false);

    let on_create = move |ev: web_sys::SubmitEvent| {
        ev.prevent_default();
        if busy.get() {
            return;
        }
        let Some(user) = state.user.get() else { return };
        let name = display_name.get().trim().to_string();
        let code = created_invite.get();
        let lang = state.lang.get();

        if name.is_empty() {
            state.notify(t(lang, "Lütfen adınızı girin.", "Please enter your name."), true);
            return;
        }

        busy.set(true);
        spawn_local(async move {
            match create_house(&user.uid, &name, &code).await {
                Ok((hid, key)) => {
                    state.house_id.set(Some(hid));
                    state.house_key.set(Some(key));
                    state.invite_code.set(Some(code));
                    refresh_house_data(state).await;
                }
                Err(e) => state.notify(e, true),
            }
            busy.set(false);
        });
    };

    let on_join = move |ev: web_sys::SubmitEvent| {
        ev.prevent_default();
        if busy.get() {
            return;
        }
        let Some(user) = state.user.get() else { return };
        let name = display_name.get().trim().to_string();
        let code = join_invite.get().trim().to_uppercase();
        let lang = state.lang.get();

        if code.is_empty() {
            state.notify(t(lang, "Davet kodunu girin.", "Enter the invite code."), true);
            return;
        }
        if existing_house_id().is_none() && name.is_empty() {
            state.notify(t(lang, "Lütfen adınızı girin.", "Please enter your name."), true);
            return;
        }

        busy.set(true);
        spawn_local(async move {
            if let Some(hid) = state.house_id.get_untracked() {
                match unlock_house_with_invite(&hid, &code).await {
                    Ok(key) => {
                        state.house_key.set(Some(key));
                        state.invite_code.set(Some(code));
                        refresh_house_data(state).await;
                    }
                    Err(e) => state.notify(e, true),
                }
            } else {
                match join_house(&user.uid, &name, &code).await {
                    Ok((hid, key)) => {
                        state.house_id.set(Some(hid));
                        state.house_key.set(Some(key));
                        state.invite_code.set(Some(code));
                        refresh_house_data(state).await;
                    }
                    Err(e) => state.notify(e, true),
                }
            }
            busy.set(false);
        });
    };

    let on_logout = move |_| {
        spawn_local(async move {
            let _ = sign_out().await;
            state.user.set(None);
            state.house_id.set(None);
            state.house_key.set(None);
        });
    };

    view! {
        <div class="auth-container">
            <div class="auth-card">
                <div class="top-controls-inline">
                    <button type="button" class="icon-btn" on:click=on_logout>
                        {move || t(state.lang.get(), "Çıkış", "Logout")}
                    </button>
                </div>

                <div class="auth-logo">
                    <div class="logo-icon">"🏠"</div>
                    <h1 class="logo-text">"EvKasa"</h1>
                </div>

                {move || {
                    if existing_house_id().is_some() {
                        view! {
                            <form on:submit=on_join>
                                <p style="margin-bottom: 1rem; color: var(--text-muted); font-size: 0.9rem;">
                                    {move || t(
                                        state.lang.get(),
                                        "Verileriniz uçtan uca şifrelidir. Evinizin şifresini çözmek için ev davet anahtarını girin.",
                                        "Your data is end-to-end encrypted. Enter your house invite key to unlock.",
                                    )}
                                </p>
                                <div class="input-group">
                                    <label>{move || t(state.lang.get(), "Ev Davet Anahtarı", "House Invite Key")}</label>
                                    <input
                                        type="text"
                                        placeholder="EV-XXXX-XXXX"
                                        prop:value=move || join_invite.get()
                                        on:input=move |ev| join_invite.set(event_target_value(&ev))
                                        required
                                    />
                                </div>
                                <button type="submit" class="primary-btn" disabled=move || busy.get()>
                                    {move || t(state.lang.get(), "Evi Aç", "Unlock House")}
                                </button>
                            </form>
                        }.into_view()
                    } else {
                        view! {
                            <div>
                                <div class="tabs">
                                    <button
                                        type="button"
                                        class=move || if !is_join_tab.get() { "tab-btn active" } else { "tab-btn" }
                                        on:click=move |_| is_join_tab.set(false)
                                    >
                                        {move || t(state.lang.get(), "Ev Oluştur", "Create House")}
                                    </button>
                                    <button
                                        type="button"
                                        class=move || if is_join_tab.get() { "tab-btn active" } else { "tab-btn" }
                                        on:click=move |_| is_join_tab.set(true)
                                    >
                                        {move || t(state.lang.get(), "Eve Katıl", "Join House")}
                                    </button>
                                </div>

                                <div class="input-group">
                                    <label>{move || t(state.lang.get(), "Evdeki Adınız", "Your Name in House")}</label>
                                    <input
                                        type="text"
                                        placeholder="Ahmet"
                                        prop:value=move || display_name.get()
                                        on:input=move |ev| display_name.set(event_target_value(&ev))
                                    />
                                </div>

                                {move || if !is_join_tab.get() {
                                    view! {
                                        <form on:submit=on_create>
                                            <div class="input-group">
                                                <label>{move || t(state.lang.get(), "Eşsiz Davet Anahtarınız (Arkadaşlarınızla paylaşın)", "Unique Invite Key (Share with roommates)")}</label>
                                                <input type="text" prop:value=move || created_invite.get() readonly />
                                            </div>
                                            <button type="submit" class="primary-btn" disabled=move || busy.get()>
                                                {move || t(state.lang.get(), "Evi Oluştur ve Başla", "Create House & Start")}
                                            </button>
                                        </form>
                                    }.into_view()
                                } else {
                                    view! {
                                        <form on:submit=on_join>
                                            <div class="input-group">
                                                <label>{move || t(state.lang.get(), "Ev Davet Anahtarı", "House Invite Key")}</label>
                                                <input
                                                    type="text"
                                                    placeholder="EV-XXXX-XXXX"
                                                    prop:value=move || join_invite.get()
                                                    on:input=move |ev| join_invite.set(event_target_value(&ev))
                                                    required
                                                />
                                            </div>
                                            <button type="submit" class="primary-btn" disabled=move || busy.get()>
                                                {move || t(state.lang.get(), "Eve Katıl", "Join House")}
                                            </button>
                                        </form>
                                    }.into_view()
                                }}
                            </div>
                        }.into_view()
                    }
                }}
            </div>
        </div>
    }
}

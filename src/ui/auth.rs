use leptos::*;

use crate::firebase::{
    fetch_user_house_id, send_password_reset, sign_in, sign_in_with_google, sign_up,
};
use crate::state::{t, AppState, Lang, Theme};

#[component]
pub fn AuthView(state: AppState) -> impl IntoView {
    let is_signup = create_rw_signal(false);
    let email = create_rw_signal(String::new());
    let password = create_rw_signal(String::new());
    let password_confirm = create_rw_signal(String::new());
    let busy = create_rw_signal(false);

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

    let on_submit = move |ev: web_sys::SubmitEvent| {
        ev.prevent_default();
        if busy.get() {
            return;
        }
        let em = email.get().trim().to_string();
        let pw = password.get();
        let signup = is_signup.get();
        let pw2 = password_confirm.get();
        let lang = state.lang.get();

        if em.is_empty() || pw.len() < 6 {
            state.notify(
                t(
                    lang,
                    "Geçerli e-posta ve en az 6 karakterli şifre girin.",
                    "Enter a valid email and at least 6-character password.",
                ),
                true,
            );
            return;
        }
        if signup && pw != pw2 {
            state.notify(t(lang, "Şifreler eşleşmiyor.", "Passwords do not match."), true);
            return;
        }

        busy.set(true);
        spawn_local(async move {
            let res = if signup {
                sign_up(&em, &pw).await
            } else {
                sign_in(&em, &pw).await
            };
            match res {
                Ok(user) => {
                    if let Ok(Some(hid)) = fetch_user_house_id(&user.uid).await {
                        state.house_id.set(Some(hid));
                    }
                    state.user.set(Some(user));
                }
                Err(err) => state.notify(err, true),
            }
            busy.set(false);
        });
    };

    let on_google = move |_| {
        if busy.get() {
            return;
        }
        busy.set(true);
        spawn_local(async move {
            match sign_in_with_google().await {
                Ok(user) => {
                    if let Ok(Some(hid)) = fetch_user_house_id(&user.uid).await {
                        state.house_id.set(Some(hid));
                    }
                    state.user.set(Some(user));
                }
                Err(err) => state.notify(err, true),
            }
            busy.set(false);
        });
    };

    let on_reset = move |_| {
        let em = email.get().trim().to_string();
        let lang = state.lang.get();
        if em.is_empty() {
            state.notify(
                t(lang, "Önce e-posta adresinizi girin.", "Enter your email first."),
                true,
            );
            return;
        }
        spawn_local(async move {
            match send_password_reset(&em).await {
                Ok(()) => state.notify(
                    t(
                        lang,
                        "Şifre sıfırlama bağlantısı gönderildi.",
                        "Password reset email sent.",
                    ),
                    false,
                ),
                Err(e) => state.notify(e, true),
            }
        });
    };

    view! {
        <div class="auth-container">
            <div class="auth-card">
                <div class="top-controls-inline">
                    <button type="button" class="icon-btn" on:click=toggle_theme>
                        {move || if state.theme.get() == Theme::Dark { "☀️" } else { "🌙" }}
                    </button>
                    <button type="button" class="icon-btn" on:click=toggle_lang>
                        {move || if state.lang.get() == Lang::Tr { "TR" } else { "EN" }}
                    </button>
                </div>

                <div class="auth-logo">
                    <div class="logo-icon">"₺"</div>
                    <h1 class="logo-text">"EvKasa"</h1>
                </div>

                <div class="tabs">
                    <button
                        type="button"
                        class=move || if !is_signup.get() { "tab-btn active" } else { "tab-btn" }
                        on:click=move |_| is_signup.set(false)
                    >
                        {move || t(state.lang.get(), "Giriş Yap", "Sign In")}
                    </button>
                    <button
                        type="button"
                        class=move || if is_signup.get() { "tab-btn active" } else { "tab-btn" }
                        on:click=move |_| is_signup.set(true)
                    >
                        {move || t(state.lang.get(), "Kayıt Ol", "Sign Up")}
                    </button>
                </div>

                <form on:submit=on_submit>
                    <div class="input-group">
                        <label>{move || t(state.lang.get(), "E-posta", "Email")}</label>
                        <input
                            type="email"
                            placeholder="ornek@email.com"
                            prop:value=move || email.get()
                            on:input=move |ev| email.set(event_target_value(&ev))
                            required
                        />
                    </div>

                    <div class="input-group">
                        <label>{move || t(state.lang.get(), "Şifre", "Password")}</label>
                        <input
                            type="password"
                            placeholder="••••••••"
                            prop:value=move || password.get()
                            on:input=move |ev| password.set(event_target_value(&ev))
                            required
                        />
                    </div>

                    {move || is_signup.get().then(|| view! {
                        <div class="input-group">
                            <label>{move || t(state.lang.get(), "Şifre Tekrar", "Confirm Password")}</label>
                            <input
                                type="password"
                                placeholder="••••••••"
                                prop:value=move || password_confirm.get()
                                on:input=move |ev| password_confirm.set(event_target_value(&ev))
                                required
                            />
                        </div>
                    })}

                    <Show when=move || !is_signup.get()>
                        <div style="text-align: right; margin-bottom: 1rem;">
                            <button type="button" class="text-btn" on:click=on_reset>
                                {move || t(state.lang.get(), "Şifremi unuttum", "Forgot password?")}
                            </button>
                        </div>
                    </Show>

                    <button type="submit" class="primary-btn" disabled=move || busy.get()>
                        {move || {
                            let lang = state.lang.get();
                            if busy.get() {
                                t(lang, "İşleniyor...", "Loading...")
                            } else if is_signup.get() {
                                t(lang, "Hesap Oluştur", "Create Account")
                            } else {
                                t(lang, "Giriş Yap", "Sign In")
                            }
                        }}
                    </button>
                </form>

                <div style="margin: 1rem 0; text-align: center; color: var(--text-muted); font-size: 0.82rem;">
                    {move || t(state.lang.get(), "veya", "or")}
                </div>

                <button
                    type="button"
                    class="action-btn secondary"
                    style="width: 100%; justify-content: center;"
                    disabled=move || busy.get()
                    on:click=on_google
                >
                    <span>"G"</span>
                    <span>{move || t(state.lang.get(), "Google ile Devam Et", "Continue with Google")}</span>
                </button>
            </div>
        </div>
    }
}

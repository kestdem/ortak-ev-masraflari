use leptos::*;
use wasm_bindgen::prelude::*;

pub mod crypto;
pub mod firebase;
pub mod models;
pub mod settlement;
pub mod state;
pub mod ui;

use crate::firebase::{fetch_user_house_id, wait_for_auth};
use crate::state::{AppState, Theme};
use crate::ui::auth::AuthView;
use crate::ui::dashboard::DashboardView;
use crate::ui::house_setup::HouseSetupView;

#[component]
pub fn App() -> impl IntoView {
    let state = AppState::new();
    let auth_ready = create_rw_signal(false);

    create_effect(move |_| {
        if let Some(doc) = web_sys::window().and_then(|w| w.document()) {
            if let Some(body) = doc.body() {
                let cls = match state.theme.get() {
                    Theme::Light => "light-mode",
                    Theme::Dark => "dark-mode",
                };
                body.set_class_name(cls);
            }
        }
    });

    spawn_local(async move {
        if let Some(user) = wait_for_auth().await {
            if let Ok(Some(hid)) = fetch_user_house_id(&user.uid).await {
                state.house_id.set(Some(hid));
            }
            state.user.set(Some(user));
        }
        auth_ready.set(true);
    });

    view! {
        <div>
            {move || {
                if !auth_ready.get() {
                    view! {
                        <div class="auth-container">
                            <div class="logo-text">"EvKasa..."</div>
                        </div>
                    }.into_view()
                } else if state.user.get().is_none() {
                    view! { <AuthView state=state /> }.into_view()
                } else if state.house_key.get().is_none() {
                    view! { <HouseSetupView state=state /> }.into_view()
                } else {
                    view! { <DashboardView state=state /> }.into_view()
                }
            }}

            {move || state.toast.get().map(|msg| {
                let cls = if msg.is_error { "toast error" } else { "toast success" };
                view! {
                    <div class=cls on:click=move |_| state.toast.set(None)>
                        {msg.text}
                    </div>
                }
            })}
        </div>
    }
}

#[wasm_bindgen(start)]
pub fn main() {
    mount_to_body(|| view! { <App /> });
}

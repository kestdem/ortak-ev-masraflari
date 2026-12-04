use leptos::*;

use crate::crypto::{decrypt_json, HouseKey};
use crate::firebase::{fetch_encrypted_node, AuthUser};
use crate::models::{Expense, Member, Settlement};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    Tr,
    En,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Theme {
    Light,
    Dark,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToastMessage {
    pub text: String,
    pub is_error: bool,
}

#[derive(Clone, Copy)]
pub struct AppState {
    pub user: RwSignal<Option<AuthUser>>,
    pub house_id: RwSignal<Option<String>>,
    pub house_key: RwSignal<Option<HouseKey>>,
    pub invite_code: RwSignal<Option<String>>,
    pub members: RwSignal<Vec<Member>>,
    pub expenses: RwSignal<Vec<Expense>>,
    pub settlements: RwSignal<Vec<Settlement>>,
    pub lang: RwSignal<Lang>,
    pub theme: RwSignal<Theme>,
    pub date_from: RwSignal<String>,
    pub date_to: RwSignal<String>,
    pub toast: RwSignal<Option<ToastMessage>>,
}

impl AppState {
    pub fn new() -> Self {
        Self {
            user: create_rw_signal(None),
            house_id: create_rw_signal(None),
            house_key: create_rw_signal(None),
            invite_code: create_rw_signal(None),
            members: create_rw_signal(Vec::new()),
            expenses: create_rw_signal(Vec::new()),
            settlements: create_rw_signal(Vec::new()),
            lang: create_rw_signal(Lang::Tr),
            theme: create_rw_signal(Theme::Light),
            date_from: create_rw_signal(String::new()),
            date_to: create_rw_signal(String::new()),
            toast: create_rw_signal(None),
        }
    }

    pub fn notify(&self, text: impl Into<String>, is_error: bool) {
        self.toast.set(Some(ToastMessage {
            text: text.into(),
            is_error,
        }));
    }
}

pub fn t<'a>(lang: Lang, tr: &'a str, en: &'a str) -> &'a str {
    match lang {
        Lang::Tr => tr,
        Lang::En => en,
    }
}

pub fn filter_by_date_range(date: &str, from: &str, to: &str) -> bool {
    if !from.is_empty() && date < from {
        return false;
    }
    if !to.is_empty() && date > to {
        return false;
    }
    true
}

pub fn currency_symbol(code: &str) -> &'static str {
    match code {
        "TRY" => "₺",
        "USD" => "$",
        "EUR" => "€",
        "GBP" => "£",
        _ => "₺",
    }
}

pub async fn refresh_house_data(state: AppState) {
    let Some(house_id) = state.house_id.get_untracked() else {
        return;
    };
    let Some(key) = state.house_key.get_untracked() else {
        return;
    };

    if let Ok(raw_members) = fetch_encrypted_node(&house_id, "members").await {
        let mut list = Vec::new();
        for (_id, env) in raw_members {
            if let Ok(m) = decrypt_json::<Member>(&key, &env) {
                list.push(m);
            }
        }
        list.sort_by(|a, b| a.display_name.cmp(&b.display_name));
        state.members.set(list);
    }

    if let Ok(raw_expenses) = fetch_encrypted_node(&house_id, "expenses").await {
        let mut list = Vec::new();
        for (_id, env) in raw_expenses {
            if let Ok(e) = decrypt_json::<Expense>(&key, &env) {
                list.push(e);
            }
        }
        list.sort_by(|a, b| b.date.cmp(&a.date).then_with(|| b.timestamp.cmp(&a.timestamp)));
        state.expenses.set(list);
    }

    if let Ok(raw_settlements) = fetch_encrypted_node(&house_id, "settlements").await {
        let mut list = Vec::new();
        for (_id, env) in raw_settlements {
            if let Ok(s) = decrypt_json::<Settlement>(&key, &env) {
                list.push(s);
            }
        }
        list.sort_by(|a, b| b.date.cmp(&a.date).then_with(|| b.timestamp.cmp(&a.timestamp)));
        state.settlements.set(list);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn date_range_filter_handles_open_and_closed_bounds() {
        assert!(filter_by_date_range("2026-12-04", "", ""));
        assert!(filter_by_date_range("2026-12-04", "2026-12-01", "2026-12-31"));
        assert!(filter_by_date_range("2026-12-01", "2026-12-01", "2026-12-31"));
        assert!(!filter_by_date_range("2026-11-30", "2026-12-01", "2026-12-31"));
        assert!(!filter_by_date_range("2027-01-01", "2026-12-01", "2026-12-31"));
    }
}

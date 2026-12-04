use std::collections::{BTreeMap, BTreeSet};

use crate::models::{Expense, Member, MemberBalance, Settlement, TransferSuggestion};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CurrencySummary {
    pub currency: String,
    pub total_expense_kurus: i64,
    pub per_person_avg_kurus: i64,
    pub balances: Vec<MemberBalance>,
    pub transfers: Vec<TransferSuggestion>,
}

pub fn compute_house_summary(
    members: &[Member],
    expenses: &[Expense],
    settlements: &[Settlement],
) -> Vec<CurrencySummary> {
    if members.is_empty() {
        return Vec::new();
    }

    let mut currencies: BTreeSet<String> = BTreeSet::new();
    for e in expenses {
        currencies.insert(e.currency.clone());
    }
    for s in settlements {
        currencies.insert(s.currency.clone());
    }

    let mut sorted_members: Vec<&Member> = members.iter().collect();
    sorted_members.sort_by(|a, b| a.uid.cmp(&b.uid));
    let n = sorted_members.len() as i64;

    let mut result = Vec::with_capacity(currencies.len());

    for currency in currencies {
        let mut paid_map: BTreeMap<String, i64> = BTreeMap::new();
        let mut share_map: BTreeMap<String, i64> = BTreeMap::new();
        let mut settle_adj: BTreeMap<String, i64> = BTreeMap::new();

        for m in &sorted_members {
            paid_map.insert(m.uid.clone(), 0);
            share_map.insert(m.uid.clone(), 0);
            settle_adj.insert(m.uid.clone(), 0);
        }

        let mut total_expense_kurus: i64 = 0;

        for e in expenses.iter().filter(|e| e.currency == currency) {
            if !paid_map.contains_key(&e.paid_by) {
                continue;
            }
            total_expense_kurus += e.amount_kurus;
            *paid_map.get_mut(&e.paid_by).unwrap() += e.amount_kurus;

            let base = e.amount_kurus / n;
            let rem = e.amount_kurus % n;
            for (idx, m) in sorted_members.iter().enumerate() {
                let extra = if (idx as i64) < rem { 1 } else { 0 };
                *share_map.get_mut(&m.uid).unwrap() += base + extra;
            }
        }

        for s in settlements.iter().filter(|s| s.currency == currency) {
            if !settle_adj.contains_key(&s.from_uid) || !settle_adj.contains_key(&s.to_uid) {
                continue;
            }
            *settle_adj.get_mut(&s.from_uid).unwrap() += s.amount_kurus;
            *settle_adj.get_mut(&s.to_uid).unwrap() -= s.amount_kurus;
        }

        let mut balances = Vec::with_capacity(sorted_members.len());
        let mut creditors: Vec<(String, i64)> = Vec::new();
        let mut debtors: Vec<(String, i64)> = Vec::new();

        for m in &sorted_members {
            let paid = paid_map[&m.uid];
            let share = share_map[&m.uid];
            let net = paid - share + settle_adj[&m.uid];
            balances.push(MemberBalance {
                uid: m.uid.clone(),
                paid_kurus: paid,
                share_kurus: share,
                net_kurus: net,
            });
            if net > 0 {
                creditors.push((m.uid.clone(), net));
            } else if net < 0 {
                debtors.push((m.uid.clone(), -net));
            }
        }

        creditors.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        debtors.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));

        let mut transfers = Vec::new();
        let mut ci = 0;
        let mut di = 0;
        while ci < creditors.len() && di < debtors.len() {
            let amount = creditors[ci].1.min(debtors[di].1);
            if amount > 0 {
                transfers.push(TransferSuggestion {
                    from_uid: debtors[di].0.clone(),
                    to_uid: creditors[ci].0.clone(),
                    amount_kurus: amount,
                    currency: currency.clone(),
                });
            }
            creditors[ci].1 -= amount;
            debtors[di].1 -= amount;
            if creditors[ci].1 == 0 {
                ci += 1;
            }
            if debtors[di].1 == 0 {
                di += 1;
            }
        }

        result.push(CurrencySummary {
            currency,
            total_expense_kurus,
            per_person_avg_kurus: total_expense_kurus / n,
            balances,
            transfers,
        });
    }

    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::MemberRole;

    fn m(uid: &str) -> Member {
        Member {
            uid: uid.into(),
            display_name: uid.into(),
            role: MemberRole::Member,
        }
    }

    fn exp(paid_by: &str, amount_kurus: i64, currency: &str) -> Expense {
        Expense {
            id: "e1".into(),
            paid_by: paid_by.into(),
            amount_kurus,
            currency: currency.into(),
            category: "Market".into(),
            date: "2026-12-01".into(),
            description: "".into(),
            timestamp: 1,
        }
    }

    #[test]
    fn mutual_expenses_net_out_automatically() {
        let members = vec![m("ali"), m("veli")];
        let expenses = vec![exp("ali", 30000, "TRY"), exp("veli", 10000, "TRY")];
        let summary = compute_house_summary(&members, &expenses, &[]);
        assert_eq!(summary.len(), 1);
        assert_eq!(summary[0].total_expense_kurus, 40000);
        assert_eq!(
            summary[0].transfers,
            vec![TransferSuggestion {
                from_uid: "veli".into(),
                to_uid: "ali".into(),
                amount_kurus: 10000,
                currency: "TRY".into(),
            }]
        );
    }

    #[test]
    fn settlement_payment_reduces_debt_to_zero() {
        let members = vec![m("ali"), m("veli")];
        let expenses = vec![exp("ali", 20000, "TRY")];
        let settlements = vec![Settlement {
            id: "s1".into(),
            from_uid: "veli".into(),
            to_uid: "ali".into(),
            amount_kurus: 10000,
            currency: "TRY".into(),
            date: "2026-12-02".into(),
            note: "Havale".into(),
            timestamp: 2,
        }];
        let summary = compute_house_summary(&members, &expenses, &settlements);
        assert!(summary[0].transfers.is_empty());
    }

    #[test]
    fn three_way_split_preserves_zero_sum_on_remainder() {
        let members = vec![m("a"), m("b"), m("c")];
        let expenses = vec![exp("a", 10000, "TRY")];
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

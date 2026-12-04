use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EncryptedEnvelope {
    pub iv: String,
    pub ciphertext: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HouseMeta {
    pub id: String,
    pub salt: String,
    pub created_by: String,
    pub created_at: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MemberRole {
    Admin,
    Member,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Member {
    pub uid: String,
    pub display_name: String,
    pub role: MemberRole,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Expense {
    pub id: String,
    pub paid_by: String,
    pub amount_kurus: i64,
    pub currency: String,
    pub category: String,
    pub date: String,
    pub description: String,
    pub timestamp: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Settlement {
    pub id: String,
    pub from_uid: String,
    pub to_uid: String,
    pub amount_kurus: i64,
    pub currency: String,
    pub date: String,
    pub note: String,
    pub timestamp: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MemberBalance {
    pub uid: String,
    pub paid_kurus: i64,
    pub share_kurus: i64,
    pub net_kurus: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TransferSuggestion {
    pub from_uid: String,
    pub to_uid: String,
    pub amount_kurus: i64,
    pub currency: String,
}

pub fn parse_amount_to_kurus(input: &str) -> Result<i64, String> {
    let normalized = input.trim().replace(',', ".");
    if normalized.is_empty() || normalized.starts_with('-') {
        return Err("Tutar pozitif bir sayı olmalıdır".into());
    }
    let mut parts = normalized.split('.');
    let whole_str = parts.next().unwrap_or("");
    let frac_str = parts.next();
    if parts.next().is_some() {
        return Err("Geçersiz tutar formatı".into());
    }
    if whole_str.is_empty() || !whole_str.chars().all(|c| c.is_ascii_digit()) {
        return Err("Geçersiz tam kısım".into());
    }
    let whole: i64 = whole_str
        .parse()
        .map_err(|_| "Tutar çok büyük".to_string())?;
    let frac: i64 = match frac_str {
        None => 0,
        Some(f) => {
            if f.is_empty() || f.len() > 2 || !f.chars().all(|c| c.is_ascii_digit()) {
                return Err("Ondalık kısım en fazla 2 basamak olmalıdır".into());
            }
            let val: i64 = f.parse().map_err(|_| "Geçersiz ondalık".to_string())?;
            if f.len() == 1 {
                val * 10
            } else {
                val
            }
        }
    };
    let total = whole
        .checked_mul(100)
        .and_then(|v| v.checked_add(frac))
        .ok_or_else(|| "Tutar taşması".to_string())?;
    if total <= 0 {
        return Err("Tutar 0'dan büyük olmalıdır".into());
    }
    Ok(total)
}

pub fn format_kurus(kurus: i64, symbol: &str) -> String {
    let sign = if kurus < 0 { "-" } else { "" };
    let abs = kurus.unsigned_abs();
    let whole = abs / 100;
    let frac = abs % 100;
    format!("{sign}{symbol}{whole}.{frac:02}")
}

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

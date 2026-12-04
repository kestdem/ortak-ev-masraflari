# EvKasa - Ortak Ev Masrafları (E2EE Rust WASM)

Ev arkadaşları için uçtan uca şifreli (**AES-256-GCM**), eşit bölüşüm ve otomatik karşılıklı fitleşme (**mahsuplaşma**) özellikli ortak ev masrafı takip uygulaması.

## Özellikler
- **Hesap Zorunlu Üyelik:** Her ev arkadaşı kendi e-posta/şifre hesabıyla giriş yapar.
- **Eşsiz Davet Anahtarı:** Evi oluşturan kişi `EV-XXXX-XXXX` formatında benzersiz bir davet anahtarı üretir; diğerleri bu anahtarla eve katılır.
- **Veritabanında Şifreli Saklama (Zero-Knowledge):** Tüm harcama açıklamaları, tutarlar, kategoriler ve üye adları tarayıcıda **PBKDF2 (100.000 iterasyon, SHA-256)** ile türetilen **AES-256-GCM** anahtarıyla şifrelenip Firebase Realtime Database'e yazılır. Veritabanına doğrudan erişenler düz metin okuyamaz.
- **Eşit Bölüşüm & Otomatik Fitleşme:** Tüm ortak harcamalar ev üyelerine eşit bölünür. Her yeni harcama mevcut borç/alacak dengesini otomatik günceller ve ana ekranda *"Kim kime ne kadar göndermeli?"* özetini gösterir.
- **Sorumlu Üye & Kategoriler:** Kira ve fatura ödeyen sorumlu kişi işaretlenebilir; Kira, Faturalar, Market, Ortak Yemek, Dışarıda Hesap ve Ev Eşyası/Ekstra kategorileri desteklenir.
- **TR/EN Çift Dil & Açık/Koyu Tema**

## Kurulum

1. [index.html](index.html) içindeki `firebaseConfig` nesnesini kendi Firebase projenizin bilgileriyle güncelleyin.
2. Firebase Realtime Database'de [database.rules.json](database.rules.json) kurallarını yayınlayın.
3. Yerelde çalıştırmak için:
   ```bash
   rustup target add wasm32-unknown-unknown
   trunk serve
   ```
4. Testleri çalıştırmak için:
   ```bash
   cargo test --lib
   ```

## GitHub Pages Yayını
`main` dalına push yaptığınızda [.github/workflows/deploy.yml](.github/workflows/deploy.yml) otomatik olarak `cargo test --lib` ve `trunk build --release` çalıştırıp `dist/` çıktısını GitHub Pages'e yayınlar.

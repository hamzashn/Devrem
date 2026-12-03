# Değişiklik Günlüğü

Biçim [Keep a Changelog](https://keepachangelog.com/tr/1.1.0/) önerisine,
sürüm numaraları [Semantic Versioning](https://semver.org/lang/tr/) kurallarına uyar.

## [0.2.0] — 2026-12-03

İlk herkese açık sürüm: Windows kurulum dosyası GitHub Releases'ta.

### Güvenlik

- Dosya pencereleri Rust tarafında açılıyor. Uygulama yalnızca kullanıcının
  Aç / Kaydet penceresinde seçtiği dosyaya, türüne uygun uzantıyla yazabilir.
- Açılan `.dvrm` dosyaları için 20 MB üst sınır.

### Değişenler

- README: hazır kurulum dosyasıyla kurulum adımları.

## [0.1.0] — Yayımlanmadı

İlk sürüm.

### Eklenenler

- **Şema editörü:** sürükle-bırak yerleştirme, tel çizimi, seçim, taşıma,
  döndürme, geri al / yinele, yakınlaştırma ve kaydırma.
- **Simülasyon motoru (Rust):** MNA tabanlı DC çalışma noktası, gerçek zamanlı
  geçici durum analizi, AC (frekans) analizi ve DC tarama.
- **41 bileşen:** pasifler, transformatör, kaynaklar, diyot / LED / zener, BJT, MOSFET, optokuplör, op-amp,
  555 zamanlayıcı, lojik kapılar, flip-flop'lar, 7 segment gösterge ve çözücü,
  anahtarlar, buton, potansiyometre, lamba, ölçü aletleri.
- **Görselleştirme:** gerilime göre renklenen teller, hareketli akım noktaları,
  osiloskop, Bode diyagramı.
- **Dışa aktarma:** SPICE netlist, PNG, SVG ve CSV.
- **Örnek galerisi:** 14 hazır devre.
- Türkçe ve İngilizce arayüz, koyu tema, otomatik güncelleme altyapısı.

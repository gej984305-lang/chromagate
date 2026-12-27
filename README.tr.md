# ChromaGate

[English](README.md) | [Русский](README.ru.md) | [Deutsch](README.de.md) | [Español](README.es.md) | [Français](README.fr.md) | [Polski](README.pl.md) | [Português](README.pt.md) | Türkçe

ChromaGate, belirli bir oyun veya program için monitörünüzün rengini ve gamasını değiştiren bir Windows uygulamasıdır. Oyuna geçtiğinizde ön ayarı etkinleşir. Başka bir pencereye geçtiğinizde önceki renginiz geri döner.

Arayüz Rusça, İngilizce, Almanca, İspanyolca, Fransızca, Lehçe, Portekizce ve Türkçe dillerini destekler. İlk açılışta Windows dilini otomatik olarak seçer; "Gelişmiş" sekmesinden dili değiştirebilirsiniz.

## Neler yapar

- Her oyun için renk sıcaklığı, parlaklık, ton, kontrast, doygunluk ve gama içeren ön ayarlar saklar.
- Oyun penceresi etkin olduğunda, o pencerenin bulunduğu monitörde ön ayarı açar.
- Pencereyi `.exe` adı, pencere başlığı (tam veya kısmi) ya da düzenli ifade ile bulur. Her ön ayarın kendi programı olabilir.
- Ön ayarlar arasında tuşlar, tuş kombinasyonları veya fare düğmeleriyle geçiş yapar.
- Karşılaştırma tuşunu basılı tuttuğunuz sürece normal rengi gösterir.
- Program penceresinden alınan bir kare üzerinde yaklaşık canlı önizleme gösterir.
- Ön ayarları ve profilleri JSON olarak, profilleri ise `CG2:` metin kodlarıyla dışa ve içe aktarır.
- Sistem tepsisinde çalışır ve Windows ile başlayabilir.
- Seçtiğiniz monitörlere dokunmadan bırakabilir.

## Ekran kartı desteği

| Ayar | AMD | NVIDIA | Diğer |
| --- | --- | --- | --- |
| Doygunluk, ton | Sürücü (ADL) | Sürücü (NvAPI) | Kullanılamıyor |
| Parlaklık, kontrast, sıcaklık | Sürücü (ADL) | Gama eğrisi | Gama eğrisi |
| Gama | Gama eğrisi | Gama eğrisi | Gama eğrisi |

Doygunluk ve ton için NvAPI işlevleri NVIDIA tarafından belgelenmemiştir, bu nedenle bir sürücü güncellemesi bunları bozabilir.

AMD sürücüsü yüklü bir bilgisayarda, üçüncü bir üreticinin ekran kartına bağlı monitörde yalnızca gama uygulanır.

## Kurulum

64 bit Windows 10 veya üzeri gerekir.

1. `chromagate.exe` dosyasını [Releases](../../releases) sayfasından indirin.
2. Yazma izni olan bir klasöre koyun, örneğin `D:\Apps\ChromaGate`. Uygulama ayarlarını `.exe` dosyasının yanına kaydeder, bu yüzden `Program Files` klasöründen kaçının.
3. Çalıştırın.

`.exe` dijital olarak imzalanmadığından Windows SmartScreen ilk çalıştırmada uyarı gösterebilir.

## İlk adımlar

1. "Oyunlarım" sekmesinde "Oyun ekle"ye tıklayın ve çalışan bir program ya da `.exe` dosyası seçin.
2. "Normal" ve "Parlak" adında iki ön ayar oluşturulur. F8 aralarında geçiş yapar.
3. Bir ön ayara tıklayın ve kaydırıcıları hareket ettirin. Değişiklikler anında uygulanır ve kaydedilir.

Renk düzeltmeyi kapatmak için üst kısımdaki veya tepsi menüsündeki "Rengi kapat" düğmesine tıklayın.

Pencereyi kapatmak ChromaGate'i sistem tepsisine küçültür. Çıkmak için tepsi simgesine sağ tıklayıp "Çıkış" seçeneğini seçin.

## Windows güçlü gamayı reddederse

Windows, gama eğrisinin ne kadar değişebileceğini sınırlar. "Gelişmiş" sekmesinde bu sınırı kaldıran bir düğme vardır. Yönetici izni ister, `HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion\ICM\GdiICMGammaRange` değerini `256` yapar ve yeniden başlattıktan sonra etkin olur.

Geri almak için bu kayıt defteri değerini silin ve bilgisayarı yeniden başlatın.

## Uygulamanın oluşturduğu dosyalar

| Dosya | İçerik |
| --- | --- |
| `config.json` | Oyunlarınız, ön ayarlarınız ve ayarlarınız |
| `originals.json` | ChromaGate değiştirmeden önce her monitörün sahip olduğu renk |
| `config.json.bak`, `originals.json.bak` | Uygulamanın okuyamadığı bir dosyanın yedeği |
| `config.before-import-*.json` | Tam içe aktarmadan önce kaydedilen ayarlar |
| `crash.log` | Çökme ayrıntıları |

Bir ön ayar etkinken uygulama veya bilgisayar çökerse ChromaGate'i açıp kaydedilen rengi geri yüklemek için "Rengi kapat"a tıklayın.

## Oyunlar ve anti-cheat

ChromaGate oyunlara kod enjekte etmez ve belleklerini okumaz. Rengi ekran kartı sürücüsü ve Windows üzerinden değiştirir. Hangi pencerenin etkin olduğunu kontrol eder, Windows'tan o işlemin dosya adını sorar ve kısayollarınız için klavye ile fare düğmelerini yoklar. Önizleme için program penceresini yalnızca ChromaGate etkinken yakalar.

Hiçbir anti-cheat geliştiricisi bu uygulamayı onaylamamıştır. Oyununuzun kurallarını kontrol edin ve kendi sorumluluğunuzda kullanın.

## Kaynak koddan derleme

MSVC araçlarıyla [Rust](https://rustup.rs) kurun ve şu komutları çalıştırın:

```bat
cargo test
cargo build --release
```

Çıktı `target\release\chromagate.exe` konumuna yazılır. `build.bat` derleyip proje klasörüne kopyalar.

## Emeği geçenler

Arayüz [egui](https://github.com/emilk/egui) kullanır. NVIDIA işlev kimlikleri [NvAPIWrapper](https://github.com/falahati/NvAPIWrapper) projesinden alınmıştır.

## Lisans

[MIT](LICENSE)

<p align="center"><img src="../brand/logo.svg" alt="AlterNet logosu" width="112" height="112"></p>

<h1 align="center">AlterNet</h1>

<p align="center"><strong>Sunucu olmadan web sitesi yayınlayın ve okuyun.</strong><br>
Masaüstü tarayıcısı, komut satırı aracı ve sunucular için düğüm yazılımı olan eşler arası bir ağ.</p>

<p align="center"><a href="../../README.md">English</a> · Türkçe</p>

<p align="center">
  <a href="https://github.com/onurbaydas/AlterNet/actions/workflows/ci.yml"><img src="https://github.com/onurbaydas/AlterNet/actions/workflows/ci.yml/badge.svg" alt="CI durumu"></a>
  <a href="../../LICENSE"><img src="https://img.shields.io/badge/Lisans-AGPL_3.0-blue.svg" alt="Lisans: AGPL-3.0"></a>
  <img src="https://img.shields.io/badge/Linux%20%C2%B7%20macOS%20%C2%B7%20Windows-333" alt="Linux, macOS ve Windows">
</p>

<p align="center">
  <a href="https://onurbaydas.github.io/AlterNet/"><b>▶ Canlı demo</b></a> ·
  <a href="#kurulum">Kurulum</a> ·
  <a href="../features.md">Tüm özellikler (İngilizce)</a> ·
  <a href="../../THREAT_MODEL.md">Neyi korur, neyi korumaz (İngilizce)</a>
</p>

<p align="center"><img src="../screenshots/site.tr.png" alt="AlterNet tarayıcısında açık bir site ve bilgileri" width="100%"></p>

Bir klasör yayınlarsınız. AlterNet onu anahtarınızla imzalar, bloklara böler ve size bir `alter://` adresi verir. Adresi bilen herkes siteyi açabilir; sitenin bir kopyasını tutan herkes onu başkalarına da sunar. Böylece bilgisayarınız kapalıyken de site erişilebilir kalır.

> **Durum: 0.2, erken aşama.** Yayınlama, okuma, site saklama, isimler, etiketler, panolar, uygulamalar, onion yönlendirme ve şifreli siteler çalışıyor; birden çok gerçek düğüm çalıştıran testlerle denetleniyor. **Bağımsız bir güvenlik denetimi yapılmadı**, **herkese açık giriş düğümü henüz yok** ve biçimler değişebilir. Düğümler aynı yerel ağda birbirini kendiliğinden bulur. İnternet üzerinden bağlanmak için en az bir düğümün adresi gerekir; bu [kendi düğümünüz](../../bootstrap/README.md) olabilir.

## Deneyin

| | |
|---|---|
| **Sadece bakın** | [Çevrimiçi demo](https://onurbaydas.github.io/AlterNet/): örnek verilerle çalışır, kurulum gerekmez. |
| **Aynı ağda iki bilgisayar** | Birincide `alternet publish ./sitem`, ikincide `alternet cat alter://…` çalıştırın veya adresi tarayıcıda açın. |
| **Tek bilgisayar** | [Tek makinede iki düğüm](#tek-makinede-iki-düğüm) bölümünü izleyin. |

## Öne çıkanlar

<table>
<tr>
<td width="50%" valign="top">
<h3>Klasör yayınlama</h3>
Klasörü seçin, başlık ve etiket ekleyin; hepsi bu. Güncellemelerde adres değişmez, sürüm numarası artar ve okuyanlar daha önce gördüklerinden eski bir sürüme düşmez. <code>.env</code> gibi gizli dosyalar yayına alınmaz.
</td>
<td width="50%" valign="top">
<h3>Kendi seçtiğiniz isimler</h3>
Adreslere yalnızca sizde geçerli isimler verin, güvendiğiniz kişilerin paylaştığı isimleri kullanın, <code>docs.alice</code> gibi alt isimler dağıtın.
</td>
</tr>
<tr>
<td valign="top">
<h3>Panolar</h3>
Okuyanların cihazlarında yaşayan tartışma başlıkları. Her ileti imzalıdır. Birini gizlemek sizin kararınızdır ve yalnızca sizi etkiler.
</td>
<td valign="top">
<h3>Yalıtılmış uygulamalar</h3>
Bir site WebAssembly programı içerebilir. Program sınırlı işlem gücü ve bellekle çalışır; saate, depolamaya veya başka sitelere ancak siz izin verirseniz erişir.
</td>
</tr>
<tr>
<td valign="top">
<h3>Dört gizlilik düzeyi</h3>
Şifreli bağlantıdan onion yönlendirmeye ve Tor'a kadar. Seçilen düzey sağlanamıyorsa AlterNet daha zayıfına geçmez, durur.
</td>
<td valign="top">
<h3>Şifreli siteler</h3>
Dosya içerikleri bir parola ile şifrelenebilir. Dosya adları ve boyutları görünür kalır.
</td>
</tr>
</table>

## AlterChat ile birlikte

[AlterChat](https://github.com/onurbaydas/AlterChat) bu tarayıcının yanındaki mesajlaşma uygulamasıdır. İki program birbirinden bağımsızdır, yalnızca bağlantılar üzerinden haberleşirler:

- Yayınlarken AlterChat davetinizi eklerseniz okuyanlar **Yazara mesaj gönder** düğmesini görür.
- **AlterChat'te paylaş** siteyi bir sohbete aktarır. Gönder tuşuna yine siz basarsınız.
- AlterChat mesajlarındaki `alter://` bağlantıları kart olarak görünür ve burada açılır.

Ayrıntılar: [docs/ALTERCHAT.md](../ALTERCHAT.md) (İngilizce).

## Kurulum

Hazır paketler ilk sürüm yayınlandığında [sürümler sayfasında](https://github.com/onurbaydas/AlterNet/releases) yer alacak. O zamana kadar kaynaktan derleyin.

**Komut satırı aracı ve düğüm.** [Rust](https://rustup.rs) ve bir C derleyicisi gerekir.

```sh
git clone https://github.com/onurbaydas/AlterNet && cd AlterNet
cargo install --locked --path alternet-cli     # alternet
cargo install --locked --path alternet-node    # alternet-node
```

**Masaüstü tarayıcısı.** Node.js 22, Linux'ta ayrıca WebKitGTK geliştirme dosyaları gerekir.

```sh
sudo apt install build-essential libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev
cd alternet-browser
npm ci
npm run tauri build    # kurulum dosyaları target/release/bundle altına yazılır
```

**Docker ile düğüm.** `docker compose up -d --build`. systemd kullanan bir sunucu için [bootstrap/README.md](../../bootstrap/README.md).

## Komut satırı

```sh
alternet id                                     # adresiniz
alternet publish ./sitem --tag blog             # yayınla ve çevrimiçi kal
alternet publish ./sitem --encrypt              # yalnızca parola ile okunur
alternet cat alter://…/notlar.txt               # tek bir sayfayı yazdır
alternet fetch alter://… ./kopya                # siteyi indir
alternet pin alter://…                          # sakla ve başkalarına sun
alternet name set ayse alter://…                # sonra: alternet cat ayse
alternet search blog
alternet board post genel "Merhaba"
```

Bir veri klasörünü aynı anda tek program kullanabilir.

### Tek makinede iki düğüm

```sh
alternet-node --data-dir /tmp/node --port 4001
# ekrana yazdığı "node id" değerini not alın
alternet --data-dir /tmp/a --peer /ip4/127.0.0.1/tcp/4001/p2p/<node id> publish ./sitem
# başka bir terminalde, yukarıda yazan adresle
alternet --data-dir /tmp/b --peer /ip4/127.0.0.1/tcp/4001/p2p/<node id> cat alter://…
```

**`~/.alternet/identity.key` dosyasını yedekleyin.** Adresiniz bu dosyadır ve kaybolursa kimse geri getiremez. `alternet id --set-password` dosyayı parola ile korur.

## Katkı ve lisans

Hata bildirimleri, çeviriler ve değişiklik önerileri için [CONTRIBUTING.md](../../CONTRIBUTING.md). Güvenlik açıkları için [SECURITY.md](../../SECURITY.md). Lisans: [AGPL-3.0](../../LICENSE).

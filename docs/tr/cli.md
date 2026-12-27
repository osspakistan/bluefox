---
slug: "cli"
title: "CLI Referansı"
description: "Bluefox CLI aracı için eksiksiz kılavuz: komutlar, blok adresleri, çıktı biçimleri, yapılandırma ve çıkış kodları."
section: "Referans"
order: 2
---

`bluefox`, Bluefox'in komut satırı aracıdır. Yeni Word (`.docx`) dosyaları oluşturur, var olan dosyaları okur ve düzenler, onları PDF'ye ya da PNG'ye dönüştürür ve iki dosyayı sayfa sayfa karşılaştırır. Ayrıca bir dosyanın yapısını denetler ve tarayıcıda yerel bir önizleme sunar, `bluefox mcp` ise onu kodlama ajanları için bir MCP sunucusu olarak çalıştırır. Aynı girdi için her zaman aynı çıktıyı verdiğinden betiklerde ve CI'da kullanılabilir.

Bu sayfa her komutu örnekleriyle listeler. Ardından blok adreslerini ve çıktı biçimlerini açıklar ve çıkış kodlarıyla biter. `p12` ya da `t2/r4/c1` gibi bir blok adresi, bir belgedeki tek bir paragrafı, tabloyu, satırı ya da hücreyi adlandırır.

## Komutlar

| Komut                    | Amaç                                                                                 |
| ------------------------ | ------------------------------------------------------------------------------------ |
| `bluefox new <file>`     | Geçerli, boş bir `.docx` belgesi oluşturur (`--page letter` veya `a4`)               |
| `bluefox read <file>`    | Paragrafları ve tabloları blok adresleriyle yazdırır (`--at <addr>`)                 |
| `bluefox edit <file>`    | Dokunulmayan paket XML'ini koruyarak bir JSON düzenleme listesini temizce uygular    |
| `bluefox convert <file>` | Sayfaları PDF (`--to pdf`) veya PNG (`--to png --dpi 144 --pages 1-3`) olarak dışa aktarır |
| `bluefox diff <a> <b>`   | Her iki dosyayı işler ve değişen tam sayfa bölgelerini raporlar                      |
| `bluefox check <file>`   | OOXML şemalarını, ilişkilerini ve paket bütünlüğünü doğrular                         |
| `bluefox config`         | Etkin mizanpaj, yazıcı, saat dilimi ve yazı tipi ayarlarını gösterir                 |
| `bluefox serve`          | Diskteki belgeler için yerel bir Bluefox Docs tarayıcı önizlemesi sunar             |
| `bluefox mcp`            | `bluefox` komutlarını stdio üzerinden Model Context Protocol araçları olarak sunar   |
| `bluefox skill`          | Yapay zeka kodlama ajanları için Bluefox beceri kılavuzunu yazdırır veya kurar      |
| `bluefox update`         | Yayınlanan en son CLI sürümünü kontrol eder veya kurar                               |

## Yaygın örnekler

```sh
# Belgenin tamamını PDF'ye dönüştürün
bluefox convert report.docx --to pdf --outdir out

# 2 ile 4 arasındaki sayfaları 144 DPI PNG olarak işleyin
bluefox convert report.docx --to png --pages 2-4 --dpi 144 --outdir out

# Yalnızca ikinci tabloyu JSON olarak inceleyin
bluefox read report.docx --at t2 --format json

# İki sürümü görsel olarak karşılaştırın ve herhangi bir sayfa farklıysa 1 koduyla çıkın
bluefox diff v1.docx v2.docx --outdir diff-out

# Tek bir çalıştırmada bir mizanpaj yapılandırma değerini geçersiz kılın
bluefox convert report.docx --to pdf --set printer.dots_per_inch=1200
```

## Blok adresleri

Belge gövdesindeki her paragraf, tablo, satır ve hücre 1 tabanlı bir adrese sahiptir:

```text
p12                  Gövdenin 12. paragrafı
t2                   Gövdenin 2. tablosu
t2/r4/c1             2. tablonun 4. satırındaki 1. hücre
t2/r4/c1/p1          Bu hücrenin içindeki 1. paragraf
t2/r4/c1/t1/r1/c1/p1 Bir hücre içindeki iç içe tablo paragrafı
```

Dilbilgisi:

```text
block = "p" N | "t" N ["/r" N ["/c" N ["/" block]]]
```

Sayfalar da tüm bayraklarda (`--pages 1-3`) ve çıktılarda 1 tabanlıdır.

## Çıktı biçimleri (`--format`)

Veriler her zaman `stdout`'a yazılır; ipuçları, uyarılar ve hatalar `stderr`'e gider.

| Mod     | Davranış                                                                                                                                                                                                  |
| ------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `human` | Okunabilir satırlar; etkileşimli terminallerde varsayılan                                                                                                                                                 |
| `agent` | Başlık satırlı, kırpılmamış sekmeyle ayrılmış değerler; ajan ortam değişkenleri (`CLAUDECODE`, `CODEX_SANDBOX`, `CURSOR_AGENT`, `GEMINI_CLI`, `AI_AGENT` vb.) mevcut olduğunda otomatik olarak seçilir    |
| `json`  | `stdout` üzerinde tek bir JSON değeri, `stderr` üzerinde JSON satırı uyarıları/hataları                                                                                                                   |
| `quiet` | Yalnızca adresler veya yazılan dosya yolları, satır başına bir tane, uyarı yok                                                                                                                            |

## Çıkış kodları

| Kod  | Anlam                                                                             |
| ---- | --------------------------------------------------------------------------------- |
| `0`  | Başarılı                                                                          |
| `1`  | `diff` değişen/eklenen/kaldırılan sayfalar buldu veya `check` bir hata bildirdi   |
| `2`  | Geçersiz CLI kullanımı, bayrak, sayfa aralığı veya adres                          |
| `3`  | Giriş dosyası okunamadı                                                           |
| `4`  | Giriş geçerli bir `.docx` paketi değil veya mizanpajı oluşturulamadı              |
| `5`  | Paketlenmiş açık yazı tipleri olmayan bir derlemede yazı tipi bulunamadı          |
| `6`  | Bir `--fonts` klasörü okunamadı                                                   |
| `7`  | Çıktı dosyası zaten var ve `--overwrite` verilmedi                                |
| `8`  | Çıktı dosyası veya klasörü yazılamadı                                             |
| `9`  | `--pages` belgenin sonunu aşan bir sayfaya başvurdu                               |
| `10` | `--at` belgede bulunmayan bir blok adresini belirtti                              |
| `11` | PDF veya PNG işleme başarısız oldu                                                |
| `12` | Mizanpaj profili veya yazı tipi ortamı yüklenemedi                                |
| `13` | Düzenleme listesi geçerli JSON değildi veya geçersiz bir işlem içeriyordu         |
| `14` | Düzenleme uygulanamadı veya oluşan belge açılamadı                                |
| `15` | Bir güvenlik sınırı aşıldı (örneğin `--dpi` değerinin 600'ün üzerinde olması)     |
| `16` | İstenen yol `--allow` ile izin verilen klasörlerin dışında kaldı                  |
| `17` | Ağ isteği veya sürüm indirme başarısız oldu                                       |

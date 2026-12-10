# MalingWarna: Panduan Identitas Merek (Bilah Vermilion)

Panduan singkat dan operasional untuk penggunaan logo, warna, tipografi, dan aset produksi resmi **MalingWarna Desktop** (Arah terpilih: **Set A: Bilah Vermilion**). Dokumen PDF panduan 13 halaman lengkap tersedia di `brand/guidelines/malingwarna-guidelines.pdf`.

---

## 1. Inti Identitas & Konsep Logo

- **Mekanisme:** Keping sampel merah safelight yang terangkat diagonal dari bingkai potong melahirkan identitas kamar gelap presisi di atas permukaan arang netral tanpa bias warna biru.
- **Langkah pembeda:** Satu keping Merah Safelight (`#CC3219`) berpresisi optik ala tombol rana kamera unggulan menjadi satu-satunya sinyal utama di atas ruang kerja arang netral (`#121110`), membedakan MalingWarna dari dominasi biru Adobe Lightroom, ungu Colourlab AI, serta estetika cokelat film Dehancer.
- **Netralitas grading warna:** Permukaan arang netral (`#0D0C0C` / `#121110` / `#191817`) dan kertas arsip (`#F4F3F1` / `#FFFFFF`) memiliki chroma amat rendah (`C <= 0.005`) agar mata fotografer tidak terkena bias kontras warna simultan saat menilai foto.
- **Konstruksi geometri (`viewBox="0 0 256 256"`):**
  - `frame`: `M20 60 H102 V108 H68 V188 H148 V154 H196 V236 H20 Z`
  - `swatch`: `M136 20 H236 V120 H136 Z`
  - Seluruh sudut murni `0` dan `90` derajat, celah angkat simetris `34` unit (`13.3%` kanvas) agar tidak pernah menutup pada ukuran `16 px`.
  - Versi putih terbalik (`malingwarna-symbol-white.svg`) ditipiskan `2` unit secara optik untuk mencegah efek pelebaran cahaya (*irradiation*) di atas latar gelap.

---

## 2. Variasi Logo & Kapan Menggunakannya

| Variasi | Berkas Master (`brand/svg/`) | Penggunaan |
| :--- | :--- | :--- |
| **Horizontal (Latar Terang)** | `malingwarna-lockup-horizontal-light.svg` | Header dokumen, situs terang, README mode terang |
| **Horizontal (Latar Gelap)** | `malingwarna-lockup-horizontal-dark.svg` | Header aplikasi mode gelap, README mode gelap, presentasi gelap |
| **Vertikal / Stacked** | `malingwarna-lockup-stacked-light.svg`, `malingwarna-lockup-stacked-dark.svg` | Bidang persegi, sampul rilis, kartu profil |
| **Simbol (Latar Terang / Gelap)** | `malingwarna-symbol-light.svg`, `malingwarna-symbol-dark.svg` | Header aplikasi padat (`22..24 px`), avatar, ruang sempit di dekat nama merek |
| **Satu Warna (Hitam / Putih / Vermilion)** | `malingwarna-symbol-black.svg`, `malingwarna-symbol-white.svg`, `malingwarna-symbol-mono-vermilion.svg` | Cetak satu warna, stempel, watermark, latar foto gelap/terang, latar vermilion solid |
| **Ikon Aplikasi (Tile Arang Netral)** | `malingwarna-app-icon.svg` + `brand/app-icons/icon.ico` | Ikon `.exe` Windows, taskbar, Start Menu, Alt+Tab, favicon web |

---

## 3. Ruang Aman & Ukuran Minimum

- **Ruang aman (*clear space*):** Sisakan ruang kosong minimal **`1 x tinggi kapital wordmark`** (atau **`0.5 x lebar simbol`** untuk pemakaian simbol tunggal) di keempat sisi logo. Tidak boleh ada teks, tepi jendela, atau ikon lain masuk ke area ini.
- **Ukuran minimum:**

| Versi | Layar (Screen) | Cetak (Print) | Catatan |
| :--- | :---: | :---: | :--- |
| **Lockup Horizontal** | Tinggi `24 px` (lebar ~`110 px`) | Lebar `28 mm` | Di bawah tinggi `24 px`, ganti ke simbol tunggal |
| **Lockup Vertikal** | Tinggi `48 px` | Tinggi `18 mm` | Jangan dipakai pada bilah navigasi tipis |
| **Simbol Tunggal / Favicon** | `16 x 16 px` | `6 x 6 mm` | Gunakan `brand/app-icons/icon.ico` atau `brand/web/favicon.svg` |

---

## 4. Sistem Warna Resmi (Nol Biru, Nol Ungu)

Seluruh rasio kontras diverifikasi secara matematis dengan `antislop-human/contrast-check.py` dan `brand-identity` audit (`0 gate`, `0` peringatan buta warna CVD, `0` bendera AI-default).

| Nama Warna | Peran | HEX | RGB | OKLCH | Lab D50 (Referensi Cetak) |
| :--- | :--- | :--- | :--- | :--- | :--- |
| **Merah Safelight** | Warna inti merek, keping logo, & CTA primer | `#CC3219` | `204, 50, 25` | `0.556, 0.194, 31.9` | `46.7, 59.7, 51.7` |
| **Safelight Hover** | Interaksi hover CTA primer | `#B02914` | `176, 41, 20` | `0.495, 0.175, 31.7` | `40.4, 53.6, 45.6` |
| **Tembaga Gelap** | Aksen merek sekunder & cetak | `#422818` | `66, 40, 24` | `0.305, 0.047, 51.3` | `19.2, 11.1, 15.7` |
| **Emas Sinyal (Gelap)** | Cincin fokus & pegangan aktif mode gelap | `#F4C430` | `244, 196, 48` | `0.838, 0.159, 89.2` | `81.8, 3.8, 72.1` |
| **Amber Ukur (Terang)** | Cincin fokus & pegangan aktif mode terang | `#8C5300` | `140, 83, 0` | `0.495, 0.110, 67.0` | `41.1, 18.8, 49.4` |
| **Arang Kamar Gelap** | Latar utama mode gelap & tile ikon | `#121110` | `18, 17, 16` | `0.178, 0.003, 67.7` | `5.8, 0.2, 0.6` |
| **Panel Arang** | Permukaan sidebar & inspektor gelap | `#191817` | `25, 24, 23` | `0.209, 0.003, 67.7` | `8.7, 0.2, 0.7` |
| **Tinta Hangat Terang** | Teks utama & bingkai logo di latar gelap | `#F3F2EF` | `243, 242, 239` | `0.961, 0.004, 92.0` | `95.5, -0.2, 1.5` |
| **Kertas Arsip** | Latar utama mode terang | `#F4F3F1` | `244, 243, 241` | `0.964, 0.003, 84.6` | `95.9, 0.0, 1.1` |
| **Tinta Arang Gelap** | Teks utama & bingkai logo di latar terang | `#171514` | `23, 21, 20` | `0.197, 0.005, 48.0` | `7.5, 0.8, 1.0` |

### Pasangan Latar yang Disetujui
- **Latar gelap (`#121110`, `#191817`, atau foto gelap):** gunakan `malingwarna-symbol-dark.svg` (`#F3F2EF` + `#CC3219`) atau `malingwarna-symbol-white.svg`.
- **Latar terang (`#FFFFFF`, `#F4F3F1`):** gunakan `malingwarna-symbol-light.svg` (`#171514` + `#CC3219`) atau `malingwarna-symbol-black.svg`.
- **Latar warna Merah Safelight (`#CC3219`) atau Tembaga Gelap (`#422818`):** wajib gunakan versi satu warna putih `malingwarna-symbol-white.svg` agar kontras tetap `>= 5.2:1`.
- **Pemisahan status galat dari CTA merah:** Di antarmuka aplikasi, galat dan clipping highlight memakai warna rose-crimson terpisah (`#FB7185` gelap / `#9F1239` terang) yang selalu disertai ikon `AlertCircle` atau `TriangleAlert`, sehingga tidak pernah rancu dengan tombol CTA Merah Safelight `#CC3219`.
- **Catatan cetak:** Nilai layar (HEX/RGB) bersifat eksak. Untuk kebutuhan cetak CMYK atau Pantone, berikan nilai Lab D50 di atas kepada percetakan untuk dicocokkan dengan profil ICC kertas setempat.

---

## 5. Tipografi & Lisensi

- **Wordmark & Identitas Brand:** `Schibsted Grotesk` (SemiBold `600`, Bold `700`; teks `400`/`500`, OpenType `tnum` aktif, lisensi **SIL OFL-1.1**, Google Fonts). Seluruh berkas lockup SVG sudah dikonversi ke kurva vektor (*outlined path*) tanpa elemen `<text>` sehingga tidak bergantung pada font terpasang.
- **Angka, Slider, Kurva, & Kode:** `JetBrains Mono` (`400`/`500`, `tabular-nums`, lisensi **SIL OFL-1.1**, dibundel luring).
- **Antarmuka Aplikasi Desktop (`DESIGN.md`):** Menggunakan `Poppins` (OFL-1.1) dan `JetBrains Mono` (OFL-1.1) dibundel 100% luring, atau dapat beralih penuh ke `Schibsted Grotesk` + `JetBrains Mono` melalui token di `brand/tokens/`.
- **Aturan tulis:** Gunakan *sentence case*, hindari huruf kapital seluruhnya dengan tracking lebar, dan selalu aktifkan `font-variant-numeric: tabular-nums` pada angka slider serta koordinat.

---

## 6. Larangan Pemakaian (Misuse)

1. Jangan menarik rasio horizontal atau vertikal logo.
2. Jangan memutar logo atau mengubah arah angkat keping merah safelight.
3. Jangan mengubah posisi atau skala relatif antara simbol dan wordmark pada lockup.
4. **Khusus Bilah Vermilion:** Jangan menutup celah angkat simetris antara keping vermilion dan bingkai foto.
5. **Khusus Bilah Vermilion:** Jangan memindahkan atau mengecilkan keping vermilion masuk ke dalam rongga bingkai.
6. Jangan menambahkan gradien, drop-shadow, efek glow, atau garis luar (*outline*) pada logo.
7. Jangan mengetik ulang wordmark secara manual; selalu pakai berkas SVG dari `brand/svg/`.

---

## 7. Inventaris Berkas Kit (`brand/`)

- `brand/svg/`: 10 master vektor bersih (simbol light/dark/black/white/mono-vermilion, app-icon, lockup horizontal light/dark, lockup stacked light/dark).
- `brand/png/`: Ekspor raster transparan `32`, `128`, `256`, `512`, `1024 px` untuk simbol & app icon, plus `1200 px` untuk lockup.
- `brand/app-icons/`: Paket ikon siap pakai untuk `src-tauri/icons/` (`32x32.png`, `128x128.png`, `128x128@2x.png`, `icon.png`, dan `icon.ico` multi-ukuran `16/24/32/48/64/128/256`).
- `brand/web/`: Paket ikon web (`favicon.svg`, `favicon.ico`, `favicon-16/32/48.png`, `apple-touch-icon.png`, `icon-192.png`, `icon-512.png`, `maskable-512.png`, `site.webmanifest`, `head-snippet.html`).
- `brand/guidelines/`: Panduan merek 13 halaman (`malingwarna-guidelines.pdf`, `pages/*.png`, `fonts.md`).
- `brand/tokens/`: Token desain terukur (`tokens.css`, `tokens.dtcg.json`, `tokens.scss`, `tailwind.palette.js`, `palette.gpl`, `swatches.html`, `fonts.css`).
- `brand/presentation/`: Papan presentasi mockup desktop/software (`presentation.html` dan `slide-*.png`).

---

## 8. Catatan Kejujuran & Hak Merek

Audit pustaka 1.432 logo serta pengujian vektor otomatis telah lulus tanpa duplikasi visual yang terdeteksi. Namun audit desain tidak menggantikan penelusuran hukum merek dagang; lakukan pencarian pangkalan data merek (DJKI / WIPO) dan *reverse image search* sebelum pendaftaran merek dagang komersial.

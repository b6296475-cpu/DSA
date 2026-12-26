# Bli — Aplikasi Desktop untuk NPB NYELL

**Bli** adalah aplikasi desktop native berbahasa **Rust** yang menjalankan aplikasi web (frontend NPB NYELL, sejak v1.82 bersumber dari konstanta Rust `src/frontend.rs`) di jendela aplikasinya sendiri — **tanpa membuka browser apa pun**, dengan semua fitur tetap berjalan lancar dan persis seperti yang dirancang.

Aplikasi ini menggantikan peran "host" `NPB NYELL.exe`: menyajikan halaman lewat server lokal `127.0.0.1` dan menyediakan seluruh **API jembatan NPB** (folder data permanen tanpa dialog izin berulang, baca/tulis file, sistem pembaruan & cadangan versi, mulai ulang, dan lainnya).

---

## Cara Pakai (hasil build siap jalan)

1. Ekstrak **seluruh isi ZIP** ke satu folder (misal `D:\Bli`):
   - `Bli.exe` — aplikasinya (**cukup satu file ini saja**, v1.88: exe MANDIRI — CRT statis, tidak butuh VCRUNTIME140.dll / VC++ Redistributable; loader WebView2 tertanam)
2. Klik dua kali `Bli.exe`.
3. Saat pertama kali dibuka, di halaman login pilih **FOLDER DATA** (folder tempat data JadwalSync disimpan — mis. folder `report\NPB TITIP` di jaringan). Pilihan ini **tersimpan permanen** — tidak ditanya lagi pada pembukaan berikutnya.
4. Selesai. Semua fitur (login, proses, ekspor Excel/CSV, SUMBER otomatis, dan lainnya) berjalan di dalam aplikasi.

> Prasyarat: Windows 10 (64-bit) yang pernah di-update — memakai **WebView2 Runtime** bawaan sistem. Bila muncul pesan "WebView2 tidak ditemukan", pasang sekali dari: https://developer.microsoft.com/microsoft-edge/webview2/
>
> Sejak v1.88 **Bli.exe MANDIRI (CRT statis)** — tidak lagi memerlukan Visual C++ Redistributable; galat *"VCRUNTIME140.dll was not found"* tidak muncul lagi di PC mana pun. (Exe v1.87 dan lebih lama di PC tanpa VC++ Redistributable: pasang `vc_redist.x64.exe` dari https://aka.ms/vs/17/release/vc_redist.x64.exe — atau cukup perbarui ke v1.88+.)

## Fitur pembaruan manual MENYELURUH

Inti permintaan: *"pembaruan menyeluruh dari index.html sampai file host/fs"* — semua tercakup:

| Jenis paket | Yang diperbarui |
| --- | --- |
| `xxx.html` | `index.html` saja (versi aplikasi web) |
| `xxx.zip` | **Semuanya**: `index.html` + seluruh aset pendukung di dalam ZIP (js/css/gambar/font/file data) + **`Bli.exe` (host/fs) itu sendiri** bila ZIP memuat file bernama `Bli.exe` |

Cara pakai: salin paket ke folder `update\` di sebelah `Bli.exe` → klik tombol **NPB NYELL** (pojok kanan atas aplikasi) → *Pasang pembaruan sekarang* → setuju mulai ulang bila diminta.

Aturan & jaminan:
- ZIP wajib memuat `index.html` (di akar atau dalam satu folder induk) dengan `npb-version` **naik** dari versi aktif.
- Jalur terlarang otomatis ditolak: `update\`, `backup\`, `config`, `error-log.txt`, `installed-files.json`, `..`, drive letter.
- `Bli.exe` pengganti wajib program Windows sah (header MZ) — diganti dengan aman lewat teknik rename (exe berjalan boleh di-rename di Windows), berlaku setelah mulai ulang.
- Sebelum memasang, kondisi lama **dicadangkan menyeluruh** ke `backup\app-<waktu>-<versi>\` (semua file terpasang + exe bila pernah diganti). Salinan paket disimpan di `backup\update-terpasang-<waktu>\`.
- **Rollback menyeluruh**: dari dialog versi, pilih cadangan mana pun → SEMUA file (termasuk host exe) dipulihkan; "Versi bawaan exe" membersihkan semua file pembaruan kembali ke versi tertanam.
- **Transaksi aman**: bila pemasangan gagal di tengah jalan, kondisi otomatis dipulihkan dari cadangan.
- Aset hasil pembaruan otomatis **tersaji sebagai file statis** (`/aset/app.js`, dll) dengan MIME benar; berkas sistem host (exe/dll/config/log) tidak pernah disajikan; rute tanpa ekstensi jatuh ke halaman utama (dukungan SPA).
- Cadangan dibatasi **3 terbaru** per jenis, otomatis (v1.75 — dulu 10; riwayat rollback lebih pendek, fitur rollback tetap utuh).

## File & folder yang muncul di sebelah Bli.exe

| Nama | Kegunaan |
| --- | --- |
| `index.html` | Versi aplikasi web yang sedang terpasang (muncul setelah pembaruan; bila tidak ada, versi tertanam di dalam exe yang dipakai) |
| `installed-files.json` | Daftar file yang dipasang pembaruan terakhir (dipakai rollback/pembersihan) |
| `update\` | Letakkan file pembaruan (`.html` atau `.zip`) di sini |
| `update\ditolak\` | File pembaruan yang ditolak (versi sama / tidak valid / jalur terlarang) — dibersihkan otomatis, 5 terbaru (v1.75) |
| `backup\` | Cadangan otomatis: `app-<waktu>-<versi>\` (menyeluruh) dan `update-terpasang-<waktu>\` (salinan paket). Dibatasi 3 terbaru per jenis otomatis (v1.75) |
| `error-log.txt` | Catatan galat/kejadian aplikasi (dipakai juga oleh halaman web) |

Pengaturan lokasi folder data tersimpan permanen di `%LOCALAPPDATA%\Bli\config.json`.

## Membandingkan dengan browser biasa

| Hal | Di browser | Di Bli |
| --- | --- | --- |
| Folder data | Harus dipilih ulang + izin ulang tiap buka | **Tersambung otomatis** |
| Dialog pilih folder | Milik browser | **Dialog Windows milik aplikasi** |
| Tombol versi & pembaruan | Tidak berfungsi | **Berfungsi penuh** (pasang menyeluruh, kembalikan versi, mulai ulang) |
| Alamat & bookmark | Perlu server/port | Sekali klik dari ikon |

---

## Membangun sendiri dari source (Windows)

Kebutuhan sekali saja:

1. **Rust** — pasang dari https://rustup.rs (pilih default: `x86_64-pc-windows-msvc`)
2. **Visual Studio Build Tools 2022** — komponen *"Desktop development with C++"* — https://visualstudio.microsoft.com/visual-cpp-build-tools/

Lalu (v1.81 — seluruh alat kini Rust, tidak ada lagi skrip batch/shell/Python):

```
cargo run --bin build-windows
```

atau manual:

```bat
cargo build --release
```

Hasilnya: `target\release\Bli.exe` — MANDIRI: build MSVC tidak memerlukan `WebView2Loader.dll` (loader tertanam statis di dalam exe) dan sejak v1.88 juga TIDAK memerlukan VCRUNTIME140.dll / Visual C++ Redistributable (CRT statis — otomatis lewat `.cargo/config.toml`).

### Membangun lewat GitHub Actions (tanpa pasang apa pun)

Repo ini sudah memuat workflow `.github/workflows/build.yml`. Setelah di-push ke GitHub, buka tab **Actions** → **Build Bli.exe** → jalankan → unduh artefak `Bli-windows-x64` (berisi `Bli.exe`). Tiap build berhasil juga mengkomit `Bli.exe` segar di akar repo sehingga unduhan manual tidak basi.

### Pembaruan otomatis dari repo GitHub (v1.74; unduhan sisi host sejak v1.96)

Setiap kali workflow Actions selesai, ia juga membuat dan mengkomit folder **`dist/`** ke dalam repo:

- `dist/VERSION.txt` — nomor versi aplikasi web (dibaca dari `npb-version` frontend di `src/frontend.rs`)
- `dist/Bli-update.zip` — paket pembaruan menyeluruh (`index.html` + `Bli.exe` + `WebView2Loader.dll` bila ada)

Keduanya ditulis CI **dalam satu komit yang sama**, sehingga nomor versi dan isi paket selalu sinkron.

Di aplikasi, klik tombol **NPB NYELL** (pojok kanan atas) → bagian **Pembaruan otomatis dari repo GitHub** → isi alamat repo → **CEK PEMBARUAN GITHUB**. Aplikasi membaca `dist/VERSION.txt` dari repo, membandingkan dengan versi aktif, lalu **host** (bukan halaman web) yang mengunduh `dist/Bli-update.zip`: host mengunci commit SHA terbaru lewat `api.github.com` (tanpa cache CDN), mengambil `VERSION.txt` + `Bli-update.zip` **dari commit yang sama**, memvalidasi versi di dalam zip, baru menulisnya ke folder `update\`, lalu memasangnya lewat mekanisme pembaruan menyeluruh yang sudah ada (cadangan + rollback + pembatas cadangan tetap berjalan). Repo harus **PUBLIC**.

Sejak **v1.98** pemeriksaan berjalan **OTOMATIS saat aplikasi dibuka** — bila alamat repo pernah disimpan, aplikasi memeriksa diam-diam (paling sering tiap 12 jam) lewat endpoint host `update/check` (SHA-pinned, tanpa mengunduh paket); ada versi baru → notif kecil **"PEMBARUAN v… TERSEDIA"** muncul di pojok kanan-bawah, klik untuk membuka jendela pembaruan. Tidak ada versi baru / jaringan gagal → tidak ada yang tampil.

Alur SHA-pinned inilah yang memperbaiki bug v1.95: dulu halaman web mengunduh `raw/HEAD/dist/Bli-update.zip` sendiri, sehingga saat `VERSION.txt` sudah baru tetapi zip masih lama (CI belum selesai / cache CDN), zip basi ditolak host dengan pesan "versi sama dengan yang sedang aktif".

### v2.8 — TAHAN BERHARI-HARI LAPIS KETIGA: jendela hancur → dibangun ulang otomatis; watchdog anti-macet loop; pengawas server anti-panik

Permintaan pemilik: *"tolong fiks aplikasi pada repo yang dimana ketika aplikasi tidak diclose berhari-hari ketika dipakai kembali aplikasi close sendiri tolong fiks agar bisa dipakai berhari-hari akan tetapi masih mempertahankan kestabilannya"* — lapis ketiga di atas v2.7 (denyut jantung WebView2 + pengawas server + RAM ringan), menutup tiga celah tersisa yang masih bisa membuat aplikasi tutup sendiri setelah berhari-hari terbuka.

- **Akar "close sendiri" tersisa #1 — JENDELA HANCUR TAK TERDUGA** (`src/winapp.rs`): setelah lama menganggur atau sesudah komputer tidur/bangun, galat WebView2/OS bisa menghancurkan jendela — dan aplikasi ikut menutup. Kini jalan keluar aplikasi tinggal SATU: **tombol tutup ASLI pengguna** (saat WebView2 hidup) atau mulai-ulang pembaruan. Bila jendela hancur tanpa perintah tutup, jendela + tampilan **dibangun ulang otomatis di dalam loop yang sama** (`WindowBuilder::build` dipanggil dari dalam event loop) — aplikasi tidak bisa "close sendiri" lagi.
- **Akar #2 — LOOP JENDELA MENGGANTUNG** (`src/guard.rs` baru + `src/winapp.rs`): pembuatan/pemulihan WebView2 menunggu **tanpa batas** bila prosesnya macet (`wait_with_pump` wry tidak berbatas) — jendela menjadi "tidak merespons" lalu ditutup paksa. **WATCHDOG** kini membaca *detak* loop jendela tiap 10 detik: bila diam > 3 menit (di luar dialog folder, di luar bangun-tidur — terdeteksi dari jadwal watchdog sendiri yang meleset > 60 dtk), proses WebView2 **MILIK aplikasi ini saja** dihentikan (ToolHelp32: hanya `msedgewebview2.exe` yang induknya = PID aplikasi — proses WebView2 milik aplikasi lain tidak pernah tersentuh) supaya penungguan yang menggantung kembali galat; loop lepas lalu denyut jantung v2.7 memulihkan tampilan otomatis. Cooldown 10 menit antar aksi. Logika putusannya murni dan DIUJI UNIT lintas platform (**10 uji baru** — CI Linux ikut menjalankan).
- **Akar #3 — PENGAWAS SERVER PANIK** (`src/server.rs`): pengawas v2.7 sendiri bisa mati bila ada kepanikan di dalamnya — server mati permanen lagi. Kini **anti-panik**: kepanikan di pengawas/generasi server DITANGKAP (`catch_unwind`), dicatat ke `error-log.txt`, generasi baru dimulai — pengawas tidak mungkin mati diam-diam.
- **Dialog folder aman dari watchdog**: pemilih folder (dialog modal) kini menandai "dialog terbuka" — loop memang sengaja tidak berdetak selama itu; watchdog tidak salah menganggapnya macet.
- **Jejak lebih jelas**: catatan PANIK di `error-log.txt` kini memuat **nama thread** supaya sumber masalah mudah dilacak bila laporan "close sendiri" muncul lagi.
- **Uji**: `cargo test` penuh **160 uji LULUS** (unit + integrasi API + pembaruan + jembatan + alur ITB/cache/OTP/deteksi/unduh/cek — termasuk 10 uji guard baru), golden-vector SEMUA konsisten, type-check Windows (`x86_64-pc-windows-gnu`) bersih tanpa peringatan, apply-bridges idempoten.

### v2.7 — TAHAN BERHARI-HARI: aplikasi tidak lagi close sendiri saat dibiarkan terbuka lama + RAM ringan + ATURAN OWNERSHIP repo

Permintaan pemilik: *"tolong untuk isi pada repo diberi aturan owner ship dan tolong upgrade lagi isinya soalnya ketika program dibiarkan terbuka lama dan dipakai kembali aplikasi close sendiri buat agar aplikasi bisa terbuka sampai berhari-hari dan masih bisa terpakai akan tetapi masih ringan ram"*.

- **Akar "close sendiri" #1 — server lokal MATI DIAM-DIAM** (`src/server.rs`): thread *accept* pustaka tiny_http **berhenti permanen pada galat socket pertama** yang ditemuinya (biasa terjadi sesudah komputer tidur/bangun atau aplikasi lama menganggur). Galat itu masuk antrean; pekerja lama membacanya sebagai `Err` lalu keluar — server lokal mati tanpa jejak: halaman masih tampil tetapi semua API gagal, aplikasi tampak rusak / tutup sendiri begitu dipakai lagi. **Perbaikan dua lapis**: (1) tiap pekerja memakai `recv_timeout` 15 dtk — galat palsu ("thread unblocked") diabaikan, galat nyata dari thread accept menandai server mati; (2) **PENGAWAS (supervisor)** membangun ulang server secara otomatis — port diikat ulang + pekerja baru dimulai sendiri (paling lama rehat ±15 detik). Server kini tidak bisa mati permanen — aplikasi tetap terpakai walaupun dibiarkan terbuka berhari-hari.
- **Akar "close sendiri" #2 — proses WebView2 berhenti** (`src/winapp.rs`): saat aplikasi lama menganggur / komputer tidur-bangun, proses WebView2 bisa berhenti dan efeknya menutup jendela. **DENYUT JANTUNG** tiap 20 detik kini memeriksa kesehatan WebView2 (`evaluate_script`): bila dua denyut berturut-turut tidak merespons, tampilan **dipulihkan otomatis** — WebView2 yang mati dibuang lalu dibangun ulang dengan URL yang sama (halaman dimuat ulang, data pengguna di WebViewData tetap aman). Permintaan tutup jendela yang datang saat WebView2 sedang mati bukan lagi dianggap penutupan pengguna — tampilan dipulihkan dan **aplikasi tetap terbuka**.
- **Anti-panic**: satu kepanikan di loop jendela kini DITANGKAP (`catch_unwind`) — dicatat ke `error-log.txt` dan aplikasi tetap terbuka, bukan menutup jendela.
- **RAM TETAP RINGAN** saat terbuka lama: target memori WebView2 diturunkan ke **LOW** otomatis saat jendela tanpa fokus/diminimalkan (WebView2 memangkas memori penampilnya jauh lebih hemat — API resmi `MemoryUsageTargetLevel`) dan kembali **NORMAL** begitu jendela dipakai lagi (dipakai penuh, tetap responsif). Runtime WebView2 lebih lama dari 114 mengabaikannya dengan aman.
- **ATURAN OWNERSHIP repo**: berkas baru **`.github/CODEOWNERS`** — semua jalur (`*`) diwajibkan ditinjau/disetujui pemilik `@b6296475-cpu` sebelum digabung; berkas baru **`LICENSE`** — seluruh isi repo milik pemilik, semua hak dilindungi (All rights reserved), perubahan isi repo hanya lewat persetujuan pemilik; bagian **Lisensi** README diperbarui menjelaskan aturan ini.
- **Uji**: pola kode Windows (denyut jantung, pemulihan WebView2, level memori, anti-panic) tervalidasi type-check penuh terhadap target `x86_64-pc-windows-msvc`; seluruh uji Linux lama tetap hijau (`cargo test` penuh — unit + integrasi API + pembaruan + jembatan + alur ITB/cache/OTP/deteksi/unduh).

### v2.6 — ITEM TIDAK BERGERAK: upload ketplu LANGSUNG di fitur + kolom depo kini berisi NILAI KET (struktur plu,ket)

Koreksi pemilik: *"buat untuk fitur item tidak bergerak bisa uploud file ketplu soalnya hanya tertulis y dan n di kolom depo sedangkan program aslinya ada, buat agar aplikasi membaca sesuai struktur berikut plu,ket"*.

- **Kolom depo = NILAI KET** (`src/itb.rs`) — ketplu kini dibaca sebagai **peta plu→ket** (struktur `plu,ket`, kolom KET/KETERANGAN) dan kolom `depo` di laporan utama MAUPUN history berisi **nilai keterangan dari file ketplu** — persis keluaran program aslinya (sebelumnya hanya "Y"/"N"). PLU tidak ada di ketplu → `N`; ket kosong → `Y` (penanda keanggotaan). Pencocokan tetap lewat normalisasi PLU v2.5 (nol depan / huruf besar-kecil diabaikan).
- **Upload ketplu langsung di layar ITEM TIDAK BERGERAK** (frontend `src/frontend.rs`) — baris upload baru "KETPLU (plu,ket)" berdampingan TRNH1/TRNH2/MASTERDC: validasi header (kolom PLU + KET/KETERANGAN), tampil jumlah PLU, lalu modal **Timpa/Gabung/Jangan** untuk menyimpan permanen ke `data\ketplu.csv` (penyimpanan LINE00). Bila belum ada upload sesi ini, proses otomatis memakai penyimpanan permanen LINE00 seperti sebelumnya.
- **Validasi ketplu di mesin** — ketplu non-kosong tanpa kolom PLU ditolak 400 dengan pesan jelas ("struktur file harus plu,ket").
- **Uji** — uji alur baru `uji_itb_depo_ket_nilai_v26` (16 pemeriksaan: nilai KET di laporan utama & history, ket kosong → Y, tidak ada → N, normalisasi bersama nilai, ketplu tanpa kolom PLU → 400) + uji unit baru `uji_itb_run_depo_ket_nilai` di `src/itb.rs`; seluruh ekspektasi depo "Y" pada uji lama diperbarui ke nilai KET.

### v2.5 — ITEM TIDAK BERGERAK: perbaikan kolom depo (kini sama dengan program Python) + hasil masuk `laporan\`, history ke `output\`

Dua koreksi pemilik dalam satu pesan: *"hasilnya beda dengan program python lebih tepatnya di kolom depo"* dan *"hasil proses item tidak bergerak dimasukkan juga ke laporan sedangkan history stock masukkan ke output saja"*.

- **Akar masalah kolom depo "beda dengan program Python"** — logika mesin memang identik (depo = Y bila PRDCD ada di ketplu, port 1:1 dari modul Python), yang BEDA adalah *bentuk data ketplu yang diberikan ke mesin*: program Python membaca file `ketplu.csv` **mentah** (PLU "0021234" dibandingkan mentah-vs-mentah dengan PRDCD TRNH → cocok → depo Y), sementara aplikasi mengirim teks ketplu dari penyimpanan permanen LINE00 (`data\ketplu.csv` / `api.ketpluText()`) yang kuncinya **dinormalkan** (`api.normPlu`: nol di depan dibuang "0021234"→"21234" + huruf kecil). Mesin membandingkan PRDCD mentah dengan kunci ternormalisasi → PLU ber-nol depan **tidak pernah cocok** → depo "N" semua padahal Python "Y".
- **Perbaikan (mesin `src/itb.rs`)** — pencocokan depo kini lewat **normalisasi PLU di KEDUA sisi** (`norm_plu`: trim; murni angka → buang nol depan; selain itu huruf kecil — sama dengan `api.normPlu` halaman). PLU yang sama kini cocok dalam bentuk apapun: ketplu mentah (persis program Python) maupun ketplu ternormalisasi (penyimpanan permanen aplikasi). Dibuktikan uji baru `uji_itb_depo_normalisasi_ketplu`: ketplu mentah "001234"/"AB01" dan ketplu normal "1234"/"ab01" keduanya → depo Y; PLU di luar ketplu tetap N.
- **Tujuan file hasil (v2.5, sesuai permintaan)** — saat fitur diproses (folder data aktif):
  - `Item Tidak Bergerak.csv` (laporan utama 12 kolom) → `FOLDER DATA\ITEM TIDAK BERGERAK\` **DAN JUGA** `FOLDER DATA\laporan\` (satu folder laporan bersama KKSO & EXPDATE, v1.92)
  - `history_stock.csv` (41 kolom, semua PLU) → **HANYA** `FOLDER DATA\output\` — tidak lagi ditulis ke folder fitur
  - Log/ringkasan/tooltip ikut menyebut tujuan baru; diuji `scripts/test-itb-folder.js` (11 pemeriksaan).

### v2.4 — PERUBAHAN MINOR: proses kini hemat memori ~5x (RSS puncak 1,9 GB → 0,4 GB) — tidak akan kehabisan memori/close sendiri di PC 4 GB

Laporan pemilik: *"untuk proses fitur minor tetap terkendala close sendiri"* — meski History XLSX sudah ditulis streaming sejak v2.2, sisa jalur proses masih memuat seluruh data di RAM: RSS puncak terukur **1.916 MB** untuk data uji 300 ribu PLU × 26 file prdDD — di PC Windows 4-8 GB (dengan WebView2 berjalan) proses masih bisa dibunuh OS = jendela tertutup sendiri. Perbaikan menyeluruh dengan **hasil file tetap BYTE-IDENTIK** (md5 data\minor.csv, laporan\Perubahan Minor.csv, output\History_minor.xlsx identik sebelum/sesudah):

- **Parser CSV streaming (`CsvRowIter`/`CsvDictIter`)** — pengganti `read_csv_auto` untuk semua file besar proses perubahan (26 file prdDD.csv, file H, file H-1, Minor.csv, line00.csv). Dulu tiap file 300 ribu baris menahan `Vec<Vec<String>>` + `Vec<HashMap>` ≈ 300 MB transien per file; kini baris diparse satu per satu (semantik parser lama 1:1 — dibuktikan uji diferensial `test_parser_streaming_identik_memori` pada 16 jenis teks aneh: quote, escape `""`, newline dalam kutip, CRLF/LF, kolom duplikat, BOM, baris pendek/panjang, delimiter `;`/tab).
- **Meta PLU kompak (`Days` blob)** — 31 kolom harian per PLU digabung dalam **satu blob + offset [u32; 32]** menggantikan `[String; 31]` (744 B + ~26 alokasi heap per PLU; 300 ribu PLU ≈ 1 GB hanya untuk days) → kini ~1 alokasi kecil per PLU (~20x lebih hemat).
- **Tabel & hasil CSV ditulis LANGSUNG ke file baris demi baris** — `final_rows` (`Vec<BTreeMap>` ~700 B/baris ≈ 200 MB untuk 297 ribu baris) dan `table_lines`+`hasil_csv` (String gabungan ~2× ukuran file + salinan `Vec<u8>` di endpoint) dihapus seluruhnya; mesin menulis sendiri `data\*.csv` dan `laporan\Perubahan *.csv` ber-BOM ke folder utama (endpoint hanya mencatat path).
- **Penjaga heap jangka panjang** — di Linux/glibc arena malloc tiap thread pekerja membuat RSS membengkak LINIER antar proses berulang (terukur 4×: 0,37→0,75→1,13→1,51 GB); kini `M_ARENA_MAX=2` + `malloc_trim(0)` setelah endpoint convert (terukur 6 proses berturut-turut: RSS stabil ~330 MB, tidak lagi membengkak). Di Windows heap LFH dibagi antar thread sehingga kedua panggilan menjadi no-op.
- **Hasil terukur (mesin uji, data 300 ribu PLU):** RSS puncak 1.916 MB → **408 MB** (frac 310 MB, kdsb 705 MB), durasi 47 s → **22 s**, server tetap hidup; seluruh 151 uji lulus (150 + 1 baru), golden-vector konsisten, apply-bridges idempoten.

### v2.3 — LAPORAN CETAK: hasil EXPDISPLAY, EXPSTORAGE & LINEVIRTUAL kini punya folder sendiri `cetak\`

Laporan pemilik: *"tolong untuk hasil exp display, exp storage, line virtual dibuatkan folder sendiri ketika fitur di proses yang dimana nanti akan membuat folder sendiri bernama cetak"* — tiga laporan yang biasa dicetak kini otomatis terkumpul di satu folder siap-cetak tersendiri.

- **Folder baru `FOLDER DATA\cetak\`** — dibuat otomatis oleh aplikasi saat fitur diproses (juga saat tombol SIMPAN HASIL KE FOLDER DATA ditekan):
  - fitur **EXPDATE** diproses → `cetak\EXPDISPLAY.csv` + `cetak\EXPSTORAGE.csv`
  - fitur **KKSO** diproses → `cetak\LINEVIRTUAL.csv`
- **Folder `laporan\` (v1.92) tetap berjalan tidak berubah** — semua laporan tetap lengkap turun ke `laporan\`; folder `cetak\` hanya berisi persis 3 laporan siap-cetak itu dan selalu memuat versi terbaru setiap kali fitur diproses.
- Log proses tiap fitur kini mencatat baris tersendiri `✓ N laporan CETAK tersimpan ke …\cetak`; pita info dan ringkasan KKSO/EXPDATE ikut menyebut folder cetak.
- **Uji**: seluruh suite `cargo test` lokal lulus; blok-blok script frontend yang disunting tervalidasi sintaks (node --check); golden-vector tetap konsisten — perubahan hanya di lapis penyimpanan frontend, isi laporan tidak berubah.

### v2.1 — SUMBER DATA: FOLDER SUMBER OTOMATIS kini memasuki SUBFOLDER (file MASTERDC di server jaringan diambil otomatis)

Laporan pemilik: *"perbaiki pada fitur sumber data ia tidak mengambil otomatis file masterdc"* — file `MASTERDC.DBF` ditaruh di subfolder server jaringan (contoh nyata: `T:\NPB TITIP\SUMBER_MASUK\MASTERDC.DBF`, share `\\192.168.44.44\report`) dan TIDAK PERNAH diambil otomatis oleh FOLDER SUMBER OTOMATIS walau namanya cocok slot MASTER DC.

- **Akar masalah**: pemindaian folder sumber (v1.71) hanya memeriksa **tingkat teratas** folder yang dipilih — `"subfolder tidak dimasuki"` — sedangkan DATA SERVER CARI OTOMATIS sudah lama menuruni subfolder (v1.48). File data yang ditaruh di subfolder (pola umum di share jaringan seperti `report\NPB TITIP\SUMBER_MASUK`) jadi tak terlihat sama sekali.
- **Perbaikan**: `autoScan` kini menuruni **semua subfolder sampai 8 tingkat** (pengaman 40.000 entri — parameter sama dengan `srvWalk` DATA SERVER). File di subfolder diperlakukan sama dengan file di tingkat atas: diambil bila lebih baru dari isi slot, dibackup ke `BACKUP\`+`SUMBER\`, dan **file aslinya dipindah ke BACKUP dari folder induknya** (perbaikan `autoRemove` memakai handle folder induk yang dicatat saat pemindaian).
- **Laporan asal file**: status pengambilan kini menulis jalur relatif — mis. `MASTER DC ← NPB TITIP/SUMBER_MASUK/MASTERDC.DBF` — supaya dari mana file diambil selalu terlihat.
- **Seri mtime**: file senama di beberapa kedalaman → terbaru menang; sama baru → kedalaman paling dangkal (file di tingkat atas didahulukan).
- **Perilaku lain tidak berubah**: hanya file lebih baru diambil, file <1 menit terakhir dilewati (mungkin masih ditulis), TRNH BULANAN tetap upload manual, ukuran tetap dibatasi 64 MB/slot.
- **Uji**: reproduksi Node (mock folder jaringan `T:\NPB TITIP\SUMBER_MASUK`) membuktikan skenario lama gagal total dan v2.1 menemukan + memilih file; `cargo test` **149 uji lulus** (117 unit + 32 integrasi, termasuk uji baru `uji_sumber_auto_pindai_subfolder` yang menjaga frontend tertanam tetap memuat pemindaian subfolder — regresi masa depan langsung gagal CI); 18/18 blok script frontend valid sintaks.

### v1.99 — DETEKSI PENDUKUNG: notif SEKALI SAJA (bertahan lintas pembaruan) + pemasangan otomatis yang benar-benar jalan + tombol PASANG SEKARANG

Laporan pemilik: *"sebelumnya kan aplikasi mendeteksi aplikasi yang belum ada nah akan tetapi setiap update notife tersebut muncul terus kan sudah tersimpan di komputer riwayatnya dan untuk install paksa jika tidak mememiliki aplikasi yang dibutuhkan tidak bekerja/tidak mau menginstal otomatis"*. Dua akar masalah ditemukan dan diperbaiki:

- **Akar 1 — notif muncul terus**: simpanan `deteksi.json` dinyatakan basi setiap versi aplikasi berubah (pembaruan) sehingga deteksi diulang dan spanduk muncul LAGI; lebih parah lagi, frontend menampilkan spanduk kapan pun `!ok || !lengkap` — di PC tanpa rust/git itu berarti SETIAP pembukaan. **Perbaikan**: simpanan kini memuat daftar `dilaporkan` (id alat yang kekurangannya SUDAH dinotifikasikan) yang **dibawa lintas versi**; respons `deteksi/status` memuat `kurangBaru` (alat kurang yang *belum* pernah dilaporkan) dan **hanya itu** yang memunculkan spanduk. Setelah spanduk tampil, frontend memanggil endpoint baru **`POST /api/deteksi/ack`** → riwayat "sudah dibaca" tersimpan permanen. Notif muncul lagi hanya bila ada alat BARU yang kurang, atau alat yang tadinya terpasang lalu hilang lagi. Alat yang terpasang otomatis dikeluarkan dari daftar (hilang lagi kelak → dinotifikan sekali lagi). Simpanan generasi lama (v1.86-v1.98, tanpa field baru) tetap terbaca — `serde` default.
- **Akar 2 — "install paksa" tidak jalan**: pemasangan otomatis hanya dinyalakan saat deteksi BARU (`baru=true`) — begitu hasil tersimpan, alat yang kurang TIDAK PERNAH dipasang otomatis lagi, dan tombol pemasangan hanya muncul untuk upaya yang GAGAL pada sesi berjalan (alat kurang dari simpanan tidak punya tombol sama sekali). **Perbaikan**: (a) host menyalakan pemasangan otomatis **setiap kali `deteksi/status` dibaca** untuk semua alat yang kurang; (b) setiap upaya TERCATAT di `deteksi.json` (`coba`: waktu + hasil + kegagalan beruntun) — upaya yang gagal diulang otomatis dengan **jeda backoff 1 jam → 2 jam → 4 jam → … maksimum 24 jam** supaya penginstal tidak diunduh berulang-ulang setiap pembukaan (koneksi mati / butuh admin); (c) tombol **PASANG SEKARANG** tersedia untuk SETIAP alat yang kurang (manual, tanpa jeda) — tombol COBA PASANG LAGI tetap untuk yang gagal.
- **Pintu manual di jendela versi** — tombol baru **CEK APLIKASI PENDUKUNG** (di samping CEK PEMBARUAN GITHUB) membuka kembali spanduk deteksi + pemeriksaan ulang kapan pun — memastikan tidak ada jalan buntu setelah spanduk otomatis menjadi senyap.
- **Pengerasan kecil** — simpanan versi sama tetapi alat tidak lengkap (efek samping generasi lama dari `perbarui_simpanan_alat`) kini tidak dianggap sah → deteksi penuh otomatis dijalankan ulang; `perbarui_simpanan_alat` kini membaca simpanan secara longgar sehingga entri alat lain + titipan `dilaporkan`/`coba` tidak pernah hilang.
- **Uji baru** — unit (5): `kurang_baru` + `bawa_titipan` (dilaporkan dibawa lintas versi, alat terpasang dibuang, riwayat coba ikut), jeda backoff (1/2/24 jam, sukses = tanpa jeda), `boleh_coba_otomatis` (dalam jeda vs sudah lewat), `tandai_dilaporkan` (hanya alat yang memang kurang, tak dikenal diabaikan, tak mendobel), simpanan lama tanpa field baru terbaca + simpanan alat-tidak-lengkap tidak sah. Integrasi (1, `uji_deteksi_notif_sekali_lintas_pembaruan`): kurangBaru = alat kurang yang belum dilaporkan → `deteksi/ack` tersimpan → pembukaan berikutnya senyap → **simulasi PEMBARUAN APLIKASI** (simpanan versi lama → deteksi ulang `baru=true` TETAPI `kurangBaru` tetap kosong — notif tidak muncul lagi) → alat baru hilang → notif sekali lagi → ack id jahil ditolak tanpa sisa. Total **148 uji lulus** — 117 unit (+5) + seluruh uji integrasi (+1 alur deteksi); golden-vector tetap konsisten; 17/17 blok script frontend valid sintaks.

### v1.98 — CEK PEMBARUAN OTOMATIS saat aplikasi dibuka + pengerasan server + CI ber-cache

Permintaan pemilik: *"jelajahi semua isi repo dan langsung upgrade apa yang menurutmu kurang/perlu diupgrade"*. Dari penjelajahan menyeluruh, kekurangan terbesar adalah deteksi versi baru yang selama ini **manual** (harus buka jendela versi → tekan CEK PEMBARUAN GITHUB) — padahal "aplikasi tidak mendeteksi versi terbaru" adalah keluhan berulang (v1.91, v1.96).

- **Cek pembaruan otomatis (senyap)** — ~6 detik setelah aplikasi dibuka, bila alamat repo GitHub pernah disimpan, halaman memanggil endpoint host baru `POST /api/update/check`; versi repo lebih baru → notif kecil pojok kanan-bawah **"⬆ PEMBARUAN vX.X TERSEDIA"** (klik = buka jendela pembaruan; X / 60 detik = tutup). Bukan lebih baru / host gagal / repo belum disimpan → tidak ada yang tampil, tidak pernah mengganggu pemakaian. **Jeda 12 jam** antar-cek menjaga jatah `api.github.com` (60 permintaan/jam per IP).
- **Endpoint `POST /api/update/check` (host)** — `update::cek_pembaruan`: jalur **UTAMA SHA-pinned** sama seperti unduhan v1.96 (`api.github.com` → SHA commit → `raw/{SHA}/dist/VERSION.txt` — URL per-SHA unik, mustahil kena cache CDN lama), **CADANGAN raw/HEAD** tanpa api.github.com (bebas batas laju) bila jalur utama ditolak. Hanya `VERSION.txt` (puluhan byte) yang diambil — tanpa menyentuh zip/`update\`. Balasan `{ok, current, repoVersion, newer, via, catatan}`; repo tidak sah/tidak terjangkau → 400 `{ok:false, error}`.
- **Tombol CEK PEMBARUAN GITHUB ikut menyegarkan** — kini memakai `ghFetchVer` (host `update/check` dulu; fallback `raw/HEAD` frontend bila host exe masih versi lama) sehingga versi yang TAMPIL pun SHA-pinned segar, bukan salinan CDN.
- **Pengerasan server** — semua jawaban kini membawa header `X-Content-Type-Options: nosniff` (WebView2 tidak boleh menafsirkan jawaban JSON/bytes sebagai halaman lain); daftar blacklist penyaji statis diperluas (folder `dist/`, `src/`, `tests/`, `target/`, `.cargo/`, `.github/`, `Cargo.toml/lock`, `build.rs`, `push-log.txt`, serta ekstensi `.rs .env .pem .key .pfx .p12 .crt .csr`) — berlaku bila exe dijalankan dari dalam checkout repo, tidak memengaruhi aset pembaruan menyeluruh (index.html + js/css/gambar).
- **CI lebih cepat** — `Swatinem/rust-cache@v2` dipasang di job Linux (uji) dan Windows (build): dependensi + target build tidak dikompilasi ulang dari nol setiap push (kunci otomatis mengikuti Cargo.lock).
- **Uji baru** — integrasi `tests/cek_flow.rs` (5 uji, server GitHub tiruan dengan konfigurasi yang bisa diubah saat uji berjalan): versi lebih baru → `newer:true` via `@SHA`; versi **sama dengan aktif** (diambil dinamis dari `/api/versions`, tidak bergantung nomor keras) dan versi lebih lama → `newer:false`; alamat jahil → 400 tanpa menyentuh jaringan; api.github.com 403 → jalur cadangan `@HEAD` + catatan; repo 404 → pesan syarat PUBLIC. Uji fungsional Node untuk logika frontend baru (`ghFetchVer`/`ghAutoCheck`/`ghToastTampil` — fungsi ASLI diekstrak dari `src/frontend.rs`): 16 pemeriksaan (host dipakai bila ada, fallback raw/HEAD, senyap tanpa repo/dalam jeda/bukan lebih baru/host gagal, notif tampil + stempel cek tercatat, klik isi buka jendela versi, X menutup tanpa membuka). Total **142 uji lulus** — 112 unit + seluruh uji integrasi (+5 alur cek); golden-vector tetap konsisten; 17/17 blok script frontend valid sintaks.

### v1.96 — PEMBARUAN GITHUB: unduhan zip basi ditolak host ("versi sama dengan yang sedang aktif")

Laporan pemilik (tangkapan layar jendela "NPB NYELL — versi & pembaruan"): status menampilkan **TERSEDIA pembaruan 1.95** (aktif v1.94), tetapi saat dipasang muncul **"Pembaruan DITOLAK: Bli-update.zip: versi sama dengan yang sedang aktif (v1.94)"** dan file dipindah ke `update\ditolak`.

- **Akar masalah** — halaman web mengunduh `dist/Bli-update.zip` sendiri lewat `raw.githubusercontent.com/REPO/HEAD/...` dan menulisnya mentah-mentah ke `update\` tanpa memeriksa versi di dalamnya. `dist/VERSION.txt` (komit sumber) dan `dist/Bli-update.zip` (komit CI) di-push **terpisah beberapa menit**, ditambah cache tepi CDN — jadi saat tombol UNDUH ditekan di jendela waktu itu, nomor versi terbaca baru (1.95) tetapi zip yang terunduh masih lama (v1.94 = versi aktif) sehingga ditolak host. Cadangan `cdn.jsdelivr.net@HEAD` juga bukan ref yang sah sehingga tidak pernah berfungsi.
- **Perbaikan (unduhan pindah ke sisi host)** — endpoint baru `POST /api/update/download` (`update::download_update`) dengan DUA jalur: **UTAMA SHA-pinned** — host mengunci **commit SHA** terbaru lewat `api.github.com` (jawaban tanpa cache CDN), mengambil `dist/VERSION.txt` **dan** `dist/Bli-update.zip` dari **commit yang sama** (URL per-SHA unik → tidak mungkin kena cache lama), versi di dalam zip wajib sama dengan `VERSION.txt`; **CADANGAN raw/HEAD** — tanpa `api.github.com` (bebas batas laju 60 permintaan/jam per IP, sering kena IP bersama/CGNAT), versi zip cukup lebih baru dari versi aktif. Kedua jalur **memvalidasi isi zip** (`load_package`) sebelum menyentuh `update\` — paket basi/tidak-naik tidak pernah lagi sampai ke `update\`, dan pesan galat menjelaskan kondisi sebenarnya (mis. "repo belum konsisten — tunggu CI 1-2 menit lalu COBA LAGI").
- **Rilis dist kini atomik** — komit sumber **tidak lagi** menaikkan `dist/VERSION.txt` manual; CI menulis `VERSION.txt` + `Bli-update.zip` **bersama-sama dalam satu komit dist**, sehingga jendela "VERSION.txt baru + zip lama" tidak terbentuk lagi.
- **Frontend** — alur admin & operator (persetujuan Telegram) memakai `ghUnduhPaket()` → `update/download` lalu `update/apply` seperti sebelumnya; fungsi lama `ghZipNames`/`ghFetchZip`/`ghStageZip` (unduh + tulis mentah dari WebView) dihapus.
- **Uji baru** — unit: `normalize_repo` (URL lengkap/.git/SCP/segmen jahil), `versi_teks_sah`, `bandingkan_versi`, `url_host`; integrasi `unduh_flow`: server **GitHub tiruan** (tiny_http) menyajikan `/repos/u/r`, `/repos/u/r/commits/main`, `raw` per-SHA — unduh sukses → paket tervalidasi & terpasang, zip basi (VERSION.txt ≠ isi zip) → 400 "belum konsisten" + `update\` tetap bersih, zip lebih lama/`=` versi aktif → 400, sisa `.npbtmp` dibersihkan, dan alur lengkap unduh→apply→versi aktif berubah. Total **137 uji lulus** — 112 unit (+6) + seluruh uji integrasi (+9 fungsi alur unduh baru, termasuk 2 uji jalur cadangan saat api.github.com dibatasi); golden-vector tetap konsisten; 17/17 blok script frontend valid sintaks.

### v1.95 — PERBAIKAN BUG BERANDA: layar ITEM TIDAK BERGERAK tertinggal setelah kembali ke MENU UTAMA

Laporan pemilik: *"terjadi bug pada beranda yang dimana setelah membuka fitur item tidak bergerak tampilan tetap muncul di beranda atau stuck"* — terkonfirmasi dari tangkapan layar: kartu MENU UTAMA dan panel ITEM TIDAK BERGERAK tampil BERSAMAAN (layar fitur "menempel"/stuck di beranda).

- **Akar masalah** — tombol "MENU UTAMA" (`npbShowMenu` → `chromeHide`) menyembunyikan layar fitur berdasarkan daftar `TABS` yang tidak memuat `"itb"` (fitur ITEM TIDAK BERGERAK ditambahkan di v1.90 tetapi lupa didaftarkan), sehingga `itbModule` tidak pernah disembunyikan saat kembali ke beranda. `switchTab` (pintu masuk fitur) sudah benar memuat `itb` — itu sebabnya layar bisa DIBUKA tetapi tidak bisa "ditutup".
- **Perbaikan** — `"itb"` ditambahkan ke daftar `TABS` **dan** `chromeHide` kini menyapu **SEMUA** `section[id$="Module"]` (pengaman generik): fitur baru apa pun di masa depan tidak akan bisa tertinggal tampil di beranda meski lupa didaftarkan.
- **Bonus** — pil versi di beranda (`VERSI …` di samping judul G034) yang tertinggal di v1.93 disinkronkan ke v1.95.
- **Uji baru** — `test_menu_utama_menyembunyikan_semua_layar_fitur` (regresi Rust: semua section fitur wajib terdaftar di TABS/sapuan generik + `switchTab` wajib mengenal semuanya) + simulasi DOM Node yang menjalankan blok MENU UTAMA & `switchTab` ASLI: buka ITB → kembali ke MENU UTAMA → 13/13 layar fitur tersembunyi (kode v1.94 GAGAL di pemeriksaan yang sama — bug terbukti tertangkap), tanpa regresi fitur lain, dan fitur dummy yang tidak terdaftar pun ikut tersapu. Total **122 uji lulus** — 106 unit (+1) + seluruh uji integrasi; golden-vector tetap konsisten; 17/17 blok script frontend valid sintaks.

### v1.94 — HAPUS CACHE: buka folder data, pilih yang TIDAK boleh dihapus + notif persentase

Permintaan pemilik: *"fitur hapus cache tidak berjalan seperti yang saya bayangkan — buat fitur tersebut membuka folder data yang sebelumnya dipilih lalu memilih folder manakah yang tidak boleh dihapus, untuk sisanya langsung hapus bersih saja; berikan notif nya juga jika program masih berjalan menghapus sampah berapa % proses berjalan"*. Semua diuji dulu (121 uji lulus tanpa galat) sebelum di-push.

- **Membuka folder data yang sebelumnya dipilih** — tombol HAPUS CACHE SEKARANG (jendela PENGATURAN, khusus admin) kini menampilkan dialog berisi **daftar folder/file di FOLDER DATA UTAMA** yang sebelumnya dipilih pengguna (root `main` dari config host; endpoint baru `POST /api/cache/preview`), lengkap dengan jumlah file + ukuran tiap item.
- **Pilih folder mana yang TIDAK boleh dihapus** — daftar centang: **yang dicentang = DIPERTAHANKAN** (bawaan: semua tercentang, aman), yang tidak dicentang **dihapus bersih beserta seluruh isinya** oleh pekerjaan latar host (`src/cache.rs::mulai`). Pencocokan nama dilindungi TANPA peduli huruf besar/kecil (semantik Windows); hanya anak LANGSUNG folder data yang disentuh — folder data itu sendiri & folder aplikasi (Bli.exe, index.html, config.json) tidak pernah tersentuh; symlink/junction dilepas sebagai tautan tanpa mengikuti isinya; file baca-saja (hasil salin jaringan/CD) dimatikan atributnya dulu supaya benar-benar terhapus.
- **Notif persentase selama proses** — pembersihan berjalan di thread latar; **notif kiri-bawah "MENGHAPUS SAMPAH… NN%"** dengan bilah progres memantau `POST /api/cache/progress` (poll 300 ms). Persen maju **per file** (total file dihitung dulu sebelum menghapus) sehingga tetap mulus walau satu folder berisi ribuan file; menampilkan fase (folder data / sampah aplikasi), item yang sedang dihapus, jumlah file + byte yang dibebaskan, dan file terkunci yang dilewati. Selesai → notif "SELESAI" + ringkasan per kategori + auto-tutup.
- **Sampah aplikasi tetap bisa dibersihkan sekalian** — centang "Bersihkan juga sampah aplikasi" (bawaan aktif) menjalankan fase kedua: pemilihan cerdas v1.93 (paket pembaruan lama, file ditolak, cadangan versi LAMA — TERBARU tetap agar rollback bisa —, log dikosongkan, cache WebView2 tanpa menyentuh Local Storage/IndexedDB/Cookies, sisa penginstal; otomatis DILEWATI saat pembaruan sedang dipasang).
- **Kunci keamanan**: gerbang admin 403 AdminOnly di **preview/clean/progress**; nama dilindungi divalidasi (tolak `/`, `\`, `..` → 400); pekerjaan kedua ditolak **409 CacheSedangBerjalan**; konfirmasi dua kali (ringkasan item yang akan dihapus + peringatan permanen).
- **Kompatibilitas**: panggilan gaya v1.93 `{"role":"admin"}` tanpa field baru tetap dijawab SINKRON dengan laporan lama — frontend versi lama tetap berfungsi.
- **Uji baru**: 4 uji unit di `src/cache.rs` (pratinjau + keep-list huruf besar/kecil + progres 100%, fase sampah aplikasi 7 kategori + cadangan terbaru selamat, tanpa folder utama, validasi nama + tolak sibuk) + `uji_hapus_cache_v194` di `tests/cache_flow.rs` (30 pemeriksaan: gerbang admin di 3 endpoint, pratinjau entri, nama jahil 400, keep-list dilindungi/sisanya hapus bersih termasuk output yang sengaja tidak dicentang, folder data tetap ada, sampah aplikasi ikut bersih, laporan 7 kategori + dipertahankan, gaya lama tetap sinkron). Total **121 uji lulus** — 105 unit (+4) + 1 API + 1 pembaruan + 1 jembatan + 2 OTP + 3 deteksi + 1 alur perubahan custom + 4 alur ITB + 2 alur cache + 1 alat apply-bridges; golden-vector tetap konsisten; seluruh blok script frontend tervalidasi sintaks (17/17).

### v1.93 — TRNH HARIAN vs TRNH BULANAN + HAPUS CACHE (admin) + tukar posisi G034/NPB NYELL

Tiga permintaan pemilik diterapkan sekaligus (semua diuji dulu — 101 uji unit + seluruh uji integrasi termasuk uji alur HAPUS CACHE baru lulus tanpa galat sebelum di-push):

- **"Trnh yang bulanan tidak mengambil file dari sumber… yang harian ambil saja ke sumber data setiap hari"** — kini ada keterangan jelas **TRNH HARIAN (TRNH1)** dan **TRNH BULANAN (TRNH2)** di layar ITEM TIDAK BERGERAK:
  - **TRNH HARIAN (TRNH1)** — stok H-1 s.d H-6 — tetap **diambil otomatis dari folder SUMBER setiap hari** (perilaku lama, termasuk file TRNH bernama tanggal seperti `TRNH20261115.DBF` sebagai file penuh).
  - **TRNH BULANAN (TRNH2)** — stok H-7 s.d H-31 — **TIDAK PERNAH diambil otomatis dari sumber**: file bernama TRNH2 di folder sumber **diabaikan** (`autoMatch`), tombol **AMBIL DARI SUMBER** hanya mengisi TRNH1 + MASTERDC, dan slot TRNH2 hanya terisi lewat **UPLOAD MANUAL** di layar ITB (tersimpan permanen + backup, otomatis dipulihkan saat layar dibuka lagi).
- **"Untuk trnh bulanan ingatkan update file ketika tanggal akhir bulan… ketika program dibuka notif akan muncul"** — saat program dibuka dan tanggal sudah **menjelang akhir bulan (3 hari terakhir bulan termasuk tanggal akhir bulan)**, notif **"SILAKAN UPDATE TRNH BULANAN"** muncul di MENU UTAMA (bisa ditutup; muncul lagi saat program dibuka berikutnya), lengkap dengan nama file TRNH2 terakhir yang di-upload + tombol BUKA ITEM TIDAK BERGERAK.
- **"Untuk pengguna admin pada pengaturan tambahkan fitur hapus cache… program harus pintar dalam memilih folder yang mau dihapus"** — tombol **HAPUS CACHE SEKARANG** di jendela PENGATURAN (khusus admin; host menolak non-admin 403 AdminOnly, endpoint baru `POST /api/cache/clean`, modul baru `src/cache.rs`). Program memilih sendiri yang aman dihapus: paket pembaruan lama `update\`, file ditolak `update\ditolak\`, cadangan versi LAMA `backup\` (**TERBARU dipertahankan agar rollback tetap bisa**), `error-log.txt` dikosongkan, cache WebView2 (hanya folder `Cache`/`Code Cache`/`GPUCache` dll — **Local Storage / IndexedDB / Cookies tidak disentuh**), sisa unduhan penginstal di folder sementara. Saat pembaruan sedang dipasang, kategori update/backup otomatis DILEWATI. **Folder data pengguna (output, laporan, history, slot SUMBER) TIDAK PERNAH disentuh.** Laporan per kategori (file/folder/byte dibebaskan + catatan) ditampilkan setelah selesai.
- **"Dihalaman utama tukar posisi teks g034 dengan npb nyell"** — header kecil di samping logo kini bertuliskan **NPB NYELL** (sebelumnya G034) dan judul besar halaman utama kini **G034** (sebelumnya NPB NYELL).
- **Uji baru**: `tests/cache_flow.rs` (uji alur HAPUS CACHE — gerbang admin 403, file sampah terhapus, cadangan terbaru selamat, file inti & idempotensi) + 3 uji unit di `src/cache.rs` (bersihkan aman & pintar: Local Storage/IndexedDB tiruan selamat, struktur kosong, ukuran path). Total **116 uji lulus tanpa galat** — 101 unit (+3) + 1 API + 1 pembaruan + 1 jembatan + 2 OTP + 3 deteksi + 1 alur perubahan custom + 4 alur ITB + 1 alur cache + 1 alat apply-bridges; golden-vector tetap konsisten; seluruh blok script frontend tervalidasi sintaks (17/17) + uji fungsional Node untuk `autoMatch`/`injectFeature`/pengingat TRNH bulanan (41 pemeriksaan).

### v1.92 — KKSO tanpa LINE00 + SATU folder laporan untuk semua hasil fitur + pembersihan repo

Tiga permintaan pemilik diterapkan sekaligus (semua diuji dulu — 98 uji unit + seluruh uji integrasi lulus tanpa galat sebelum di-push):

- **"Hapus saja line 00 di fitur kkso"** — laporan **LINE00 (TDKPICK) DIHAPUS dari fitur KKSO**, kini KKSO hanya menghasilkan **2 laporan: `LINEVIRTUAL` & `RESUME_VIR`** (mesin Rust `src/kkso.rs` DAN mesin JS fallback diubah sekaligus agar identik). Input **MINOR.csv & ITEM00.csv dihapus dari layar KKSO** (keduanya hanya dipakai untuk laporan LINE00 itu); slot SUMBER MINOR tetap melayani fitur LINE00 & FRAC. Statistik "LINE00 (TDKPICK)" di ringkasan dihapus; golden-vector `golden-kkso.json` ditulis ulang (log kini 12 langkah — TAHAP 9 tidak ada lagi).
- **"Hasil fitur kkso, expdate, perubahan minor/frac/kdsb ditaruh di satu folder bernama laporan"** — semua laporan HASIL kini ditulis ke **`FOLDER DATA\laporan\`** yang **dibuat otomatis oleh aplikasi** saat pertama kali menyimpan:
  - KKSO → `laporan\LINEVIRTUAL.csv`, `laporan\RESUME_VIR.csv`
  - EXPDATE → `laporan\EXPSTORAGE.csv` … `laporan\FOKUS_TDKFIFO.csv` (8 laporan)
  - PERUBAHAN FRAC/KDSB/MINOR → `laporan\Perubahan Frac.csv`, `laporan\Perubahan Kdsb.csv`, `laporan\Perubahan Minor.csv` (tabel `data\*.csv` tidak berubah)
- **"File history tetapkan saja di output"** — `History_Frac.xlsx` / `History_kdsb.xlsx` / `History_minor.xlsx` **TETAP di `FOLDER DATA\output\`** (tidak ikut pindah), begitu juga sumber bacaan `output\YYBLN\prdDD.csv`.
- **Pembersihan repo** — file yang tidak dipakai program dihapus: `JIKA-TIDAK-TERBUKA.txt`, `PERUBAHAN-push-github.txt`, dan `WebView2Loader.dll` di akar repo (exe v1.88+ mandiri — loader tertanam; tidak ada kode/CI yang membacanya). Semua file yang dipakai program, CI, dan sistem pembaruan (Bli.exe, dist/, src/, tests/, Cargo.*, build.rs, README, CARA-PAKAI, .github/, .cargo/) TIDAK disentuh.

### v1.90 — FITUR BARU: ITEM TIDAK BERGERAK (deteksi stok stagnan) — mesin murni Rust

Permintaan pemilik: *"ikuti seperti modules dan script pada zip terlampir akan tetapi memakai bahasa program rust … di zip kan ada item tidak bergerak, tambahkan fitur ke aplikasi"* — modul Python `item_tidak_bergerak.py` + 4 skrip ujinya (zip referensi) diport ke aplikasi **murni dalam bahasa Rust**:

- **FITUR BARU di menu utama: ITEM TIDAK BERGERAK** — deteksi PLU yang stoknya stagnan: stok dibaca mundur dari H-1 (kolom `STOCK06` di TRNH1) dan PLU diklasifikasi **Stuck 28 / 14 / 7 / 3 Hari** bila stoknya sama berhari-hari (run mundur kronologis: `STOCK06,05,04,03,02,01` lalu `STOCK31..07`); stok H-1 = 0 atau berubah < 3 hari tidak masuk laporan.
- **MESIN MURNI RUST** (`src/itb.rs`, ~900 baris, endpoint `POST /api/itb/process`) — sesuai permintaan, TIDAK ada mesin JavaScript: di dalam exe halaman memanggil host langsung; di browser biasa fitur menjelaskan bahwa aplikasi diperlukan. Input dikirim halaman sebagai `{kind:"csv",text}` / `{kind:"dbf",b64}` (pola KKSO/EXPDATE): **TRNH1** (stok H-1 s.d H-6), **TRNH2** (stok H-7 s.d H-31; file TRNH tunggal lengkap 31 hari juga bisa dipakai sendirian), **MASTERDC** .DBF/.CSV, dan **ketplu** (v2.6: struktur `plu,ket` — upload langsung di layar fitur ITB atau penyimpanan permanen LINE00).
- **Perilaku persis modul Python** (dibekukan 4 skrip uji referensi): `lt` dari MASTERDC menang (fallback `LT` di TRNH1 — koreksi pemilik), `depo` = **nilai KET** dari ketplu (v2.6 — ket kosong → "Y", PLU tidak ada → "N"; sebelum v2.6 hanya Y/N), `gross = acost × stock06` (acost kosong → 0), filter hanya kriteria terisi **dan ptag bukan R** (case-insensitive), cell stok KOSONG → 0 (NaN-safe — bug lama `cannot convert float NaN to integer` tidak mungkin), `TGLUPD` dibaca dinamis (format YYYYMMDD / YYYY-MM-DD / DD/MM/YYYY → H-1 = TGLUPD-1, H-3 = TGLUPD-3), dan tidak pernah ada string `nan` di keluaran.
- **Dua laporan**: `Item Tidak Bergerak.csv` (12 kolom: prdcd, desc, frac, acost, ptag, stock06, stock04, gross, kriteria, jtd, lt, depo — hanya PLU stuck & ptag ≠ R) + `history_stock.csv` (41 kolom: SEMUA PLU + stok 31 hari lengkap) — keduanya otomatis ditulis ke `FOLDER DATA\ITEM TIDAK BERGERAK\` dan bisa diunduh CSV.
- **SUMBER DATA kini 9 slot**: slot TRNH lama (cadangan, tak pernah dipakai fitur) menjadi **TRNH1** (file lama tetap terpasang di slotnya) + slot baru **TRNH2**; slot MASTER DC kini juga mengisi fitur ini (tombol AMBIL DARI SUMBER mengisi TRNH1/TRNH2/MASTERDC sekaligus).
- **Uji baru** `tests/itb_flow.rs` (4 uji / **124 pemeriksaan** — port lengkap 4 skrip Python: layout & sumber field, koreksi lt/depo/ptag-R/NaN-acost, cell stok kosong NaN-safe + URUTAN_STUCK kronologis, TGLUPD dinamis + file TRNH tunggal, MASTERDC DBF) + 4 uji unit di `src/itb.rs` (hitung_stuck, urutan kronologis, baca TGLUPD, NaN-safe). Total **111 uji lulus tanpa galat** — 98 unit (+4) + 1 API + 1 pembaruan + 1 jembatan + 2 OTP + 3 deteksi + 1 alur perubahan custom + 4 alur ITB + golden-vector tetap konsisten.

### v1.89 — PERUBAHAN FRAC/KDSB/MINOR: prdDD.csv kini benar-benar terbaca (h-1 DAN h) + tombol PILIH FOLDER SUMBER kembali

Laporan pengguna: *"file prd sudah ada di output akan tetapi tidak terbaca h-1 maamun h"* — tiga lapis penyebab diperbaiki sekaligus:

- **Tombol PILIH FOLDER (folder SUMBER custom) dikembalikan ke tab FRAC/KDSB/MINOR.** Mesin JS maupun native sebenarnya mendukung mode CUSTOM, tetapi tombolnya hilang dari HTML; sisa kode pemilihnya memanggil `__NPB.pick("src")` yang sejak v1.15 membalas folder APLIKASI **tanpa dialog** — pengguna tidak pernah bisa memilih foldernya sendiri sehingga sumber prdDD.csv tidak pernah terbaca dari folder pilihan (mesin memindai folder aplikasi yang pasti kosong). Kini `pick("custom")` membuka dialog folder asli aplikasi; hasilnya didaftarkan host sebagai root `custom<N>` (`state.register_custom_root` — tiap pemilihan kunci sendiri, tiap tab boleh beda folder), jembatan fs `/api/fs/*` membaca root itu, dan mesin native menerima `customRootKey` sehingga membaca prdDD.csv langsung dari folder pilihan di disk.
- **Gerbang mesin native dilonggarkan.** Dulu `processPerubahanHost` menuntut handle bisa-tulis (`_w`) dan hanya dipanggil saat `api.mode === "folder"` — halaman mode kompatibel (folder virtual) tidak pernah mencoba host padahal host bisa membaca folder utama langsung dari disk. Kini cukup halaman punya folder terhubung; kesepakatan folder tetap diperiksa host (`folderName` vs folder utama).
- **Kunci custom divalidasi ketat** (`state::is_custom_root_key`: hanya `custom<angka>`): kunci tidak sah/tak terdaftar membalas `{"fallback":true}` sehingga halaman lanjut ke mesin JS (membaca lewat jembatan fs) — bukan error. Dialog custom memakai event loop yang sama (`UserEvent::PickFolder`, sebelumnya `PickMain`) — di Linux uji disimulasikan lewat `BLI_TEST_PICK_CUSTOM_DIR`.
- **Uji baru** `tests/perubahan_flow.rs`: memasang folder utama, memilih folder custom dua kali (kunci berbeda), membuktikan mesin membaca h-1/h DARI FOLDER PILIHAN (pola perubahan khas folder custom, bukan folder utama) untuk FRAC/KDSB/MINOR, kunci tidak sah -> fallback, dan regresi mode AUTO tetap membaca folder utama. Total **103 uji lulus tanpa galat** — 94 unit (+2: validasi kunci custom & pendaftaran root) + 1 API + 1 pembaruan + 1 jembatan + 2 OTP + 3 deteksi + 1 alur perubahan custom + golden-vector tetap konsisten.

### v1.88 — Bli.exe MANDIRI (CRT statis): galat "VCRUNTIME140.dll was not found" hilang + deteksi Visual C++ Redistributable + pemasangan otomatisnya

Laporan pemilik: *"tolong perbaiki muncul keterangan berikut ketika aplikasi dibuka di PC yang tidak punya aplikasi pendukung seperti rust dll, harusnya fitur deteksi dipakai untuk hal semacam ini"* — di PC tanpa **Visual C++ Redistributable**, Windows menolak menjalankan `Bli.exe` v1.87 dengan *"The code execution cannot proceed because VCRUNTIME140.dll was not found"* (juga varian `VCRUNTIME140_1.dll`) **sebelum satu baris kode pun berjalan**, sehingga fitur deteksi di dalam aplikasi tidak pernah sempat menyala. Diperbaiki dua lapis:

- **EXE MANDIRI — CRT (C runtime) STATIS** (`.cargo/config.toml` → `target-feature=+crt-static` untuk semua target `*-pc-windows-msvc`): runtime Visual C++ **menyatu di dalam Bli.exe**, jadi pesan `VCRUNTIME140.dll / VCRUNTIME140_1.dll / MSVCP140.dll not found` **tidak mungkin muncul lagi** di PC mana pun — dan fitur deteksi pendukung **selalu sempat berjalan**. Berlaku otomatis untuk build CI **maupun** build lokal (`cargo build --release` / `cargo run --bin build-windows`). Ukuran exe bertambah sedikit sebagai ganti jaminan jalan di PC bersih.
- **DETEKSI "Visual C++ Redistributable (x64)"** (permintaan: *"harusnya fitur deteksi dipakai untuk hal semacam ini"*): item baru **opsional** di daftar deteksi (WebView2 tetap satu-satunya WAJIB) — memeriksa `vcruntime140.dll` + `vcruntime140_1.dll` di System32. Bila kurang → **PEMASANGAN OTOMATIS** lewat `vc_redist.x64.exe` resmi Microsoft (`https://aka.ms/vs/17/release/vc_redist.x64.exe`, senyap `/install /quiet /norestart`; kode selesai 1638 = sudah terpasang versi sama/lebih baru dan 3010 = sukses tapi butuh restart tetap dianggap BERHASIL; galat elevasi 740 → pesan "jalankan sebagai Administrator lalu COBA PASANG LAGI"). Karena Bli.exe kini mandiri, item ini menjaga kelengkapan sistem — banyak aplikasi Windows lain tetap membutuhkan runtime ini.
- Endpoint `POST /api/deteksi/pasang` kini menerima `webview2 / vcredist / rust / git`; simpanan `deteksi.json` versi lama otomatis dibuat ulang (deteksi dijalankan sekali lagi) karena versi aplikasi naik — daftar 4 alat tersimpan.
- **Uji**: total **100 uji lulus tanpa galat** — 92 unit (termasuk uji baru pencarian `vcruntime140.dll` di folder) + 2 uji alur persetujuan tombol + 3 uji alur deteksi (kini 4 alat) + 1 API + 1 pembaruan menyeluruh + 1 jembatan host; golden-vector konsisten; build CI Windows membuktikan tautan CRT statis bersih (exe baru tidak lagi mengimpor VCRUNTIME140).

### v1.87 — Persetujuan TOMBOL Telegram (APPROVE/REJECT, tanpa input kode) + deteksi disesuaikan kebutuhan repo + PEMASANGAN OTOMATIS pendukung yang belum terpasang

Program diuji dulu sampai stabil (88 uji lulus di v1.86), lalu disesuaikan tiga masukan pemilik:

- **PERSETUJUAN PEMBARUAN TANPA INPUT KODE** (permintaan: *"UNTUK OTP JANGAN DIBUAT INPUT, BUAT PESAN PADA TELEGRAM HANYA TOMBOL APPROVE/REJECT"*):
  - Pesan Telegram kini **hanya memuat dua tombol besar: ✅ APPROVE dan ❌ REJECT** (inline keyboard) — **tidak ada lagi kode 6 digit** untuk diketik di aplikasi. Panel di aplikasi juga **tanpa kolom input**: begitu operator membuka pintu pembaruan, pesan ber-tombol **dikirim OTOMATIS** ke Telegram pemilik, lalu panel hanya menampilkan "menunggu tombol ditekan" (polling status tiap 2 detik).
  - Pemilik menekan **APPROVE** → host menjawab callback Telegram, mengedit pesan menjadi "DISETUJUI ✓", dan aplikasi operator langsung **mengunduh, memasang, dan memulai ulang OTOMATIS**. Menekan **REJECT** → pemasangan dibatalkan (403 OtpRejected).
  - Thread latar host **menunggu tombol lewat getUpdates** (long-poll 5 detik) — aplikasi tetap responsif; tombol basi dari permintaan lama diabaikan diam-diam.
  - Gerbang tetap **khusus OPERATOR**: admin memasang pembaruan **tanpa persetujuan** apa pun (permintaan v1.84 tetap berlaku); status antara `OtpRequired` (belum ada permintaan) / `OtpPending` (masih menunggu tombol) / `OtpRejected` (ditolak) / `OtpExpired` (5 menit habis) — persetujuan sah **sekali pakai**; jeda anti-spam 30 detik tetap.
  - Mengubah konfigurasi yang SUDAH aktif kini juga lewat tombol: admin klik **MINTA PERSETUJUAN** → APPROVE di Telegram → **SIMPAN LAGI** (operator tetap ditolak 403 AdminOnly). Jendela PENGATURAN tetap khusus admin.
  - Endpoint `POST /api/otp/status` kini memuat `status` (`pending`/`approved`/`rejected`) + `requestId`; `POST /api/otp/request` mengirim pesan ber-tombol dan membalas `requestId`. Mode uji CI (`BLI_OTP_TEST_CODE`) menambah `POST /api/otp/test-keputusan` untuk menekan tombol dari sisi uji (produksi: 404).
- **DETEKSI DISESUAIKAN dengan yang DIPAKAI REPO** (permintaan: *"UJI DULU PROGRAM YANG ADA DI REPO LALU SESUAIKAN DI REPO TERSEBUT MEMAKAI APA SAJA BARU SESUAIKAN PADA FITUR DETEKSI"*): daftar alat kini persis kebutuhan program hasil pengujian — **WebView2 Runtime** (WAJIB, mesin jendela wry), **Rust/cargo** (membangun ulang exe), **Git** (push ke GitHub). **Node.js DIHAPUS dari daftar** — repo tidak memakainya sama sekali (frontend tertanam di Rust; tidak ada langkah build Node).
- **PEMASANGAN OTOMATIS** (permintaan: *"DAN PADA SAAT DETEKSI ADA YANG BELUM TERPASANG PROGRAM OTOMATIS MEMASANGKANNYA"*):
  - Saat **startup Windows**: bila WebView2 Runtime belum ada, aplikasi tidak lagi mati dengan pesan galat — ia **MEMASANGNYA OTOMATIS** (unduh Evergreen Bootstrapper resmi Microsoft → pasang senyap → periksa ulang) sebelum membuka jendela.
  - Saat **deteksi menemukan alat kurang** (Rust/Git): host otomatis mengunduh **penginstal resmi** (rustup dari `static.rust-lang.org`; Git for Windows 64-bit dari rilis resmi `api.github.com`), menjalankannya **senyap** di thread latar (aplikasi tidak menggantung), lalu **deteksi ulang alat itu dan memperbarui simpanan deteksi.json**.
  - Notifikasi memantau progres: **⚙ MEMASANG OTOMATIS…** → **TERPASANG OTOMATIS** (dengan versi) atau **GAGAL** + tombol **COBA PASANG LAGI** (`POST /api/deteksi/pasang {id}`).
  - Pemeriksaan unduhan: hanya HTTPS domain resmi, berkas minimal 500 KB dan harus berawalan `MZ` (program Windows sah) — berkas galat HTML/404 tertolak sebelum dijalankan. Keran darurat: `BLI_DETEKSI_PASANG_OFF=1` mematikan pemasangan otomatis. Di luar Windows (CI Linux) pemasangan menolak dengan pesan jelas (400 PasangWindowsSaja) — tidak pernah macet.
  - Deteksi ulang pasca-pasang memakai jalur standar baru: Rust dicari juga di `%USERPROFILE%\.cargo\bin`, Git juga di `Program Files\Git\cmd` (PATH proses belum memuatnya segera setelah pasang).
- **Uji**: 91 unit + 2 uji alur persetujuan tombol (pending menahan apply 403 OtpPending, APPROVE → terpasang, sekali pakai, REJECT 403 OtpRejected, jeda anti-spam) + 3 uji alur deteksi (3 alat sesuai repo tanpa Node.js, `pasangOtomatis`/`memasang`, endpoint pasang menolak anggun di Linux) — total **99 uji lulus tanpa galat**; golden-vector konsisten.

### v1.86 — Deteksi APLIKASI PENDUKUNG saat dijalankan (sekali saja, tersimpan di komputer) + pencarian SALIN FILE "cukup nama depan"

Melanjutkan v1.85 (judul tampilan utama **G034** + perbaikan SALIN FILE macet), dua penyempurnaan sesuai masukan pemilik:

- **DETEKSI APLIKASI PENDUKUNG + NOTIFIKASI** (permintaan: *"tambahkan deteksi yang bisa memberi notif yang dimana mendeteksi apk" pendukung yang dibutuhkan program seperti rust, codejs atau semacamnya, saat dijalankan simpan deteksi pada komputer agar mendeteksi sekali saja jika sudah dideteksi tidak usah. Tujuannya agar program tidak korup/error saat dijalankan"*):
  - Saat aplikasi dibuka, host memeriksa aplikasi pendukung: **WebView2 Runtime** (WAJIB — mesin tampilan jendela), **Rust/cargo** (membangun ulang exe), **Node.js/Code JS**, dan **Git** (push pembaruan ke repo). Pemeriksaan perintah berjalan PARALEL dengan batas waktu 4 detik per alat + tanpa jendela konsol berkedip di Windows — aplikasi tidak pernah menggantung karenanya.
  - Hasil **TERSIMPAN di komputer** (`deteksi.json` di sebelah `config.json`; Windows: `%LOCALAPPDATA%\Bli\deteksi.json`) sehingga **deteksi hanya berjalan SEKALI** — pembukaan berikutnya langsung membaca simpanan tanpa memeriksa ulang. Deteksi hanya diulang otomatis bila versi aplikasi berubah (setelah pembaruan mandiri), atau manual lewat tombol **CEK ULANG**.
  - **NOTIFIKASI** muncul sebagai spanduk pojok kanan bawah: hijau *APLIKASI PENDUKUNG LENGKAP* (menutup sendiri), kuning bila hanya pendukung opsional yang kurang, **merah bila pendukung WAJIB kurang** — lengkap dengan versi terpasang + saran pemasangan per alat. Pada pembukaan berikutnya spanduk hanya muncul bila masih ada masalah (dari simpanan — tanpa deteksi ulang).
  - Endpoint baru `POST /api/deteksi/status` (baca simpanan / deteksi; `{"paksa":true}` = CEK ULANG); modul baru `src/deteksi.rs` + uji `tests/deteksi_flow.rs`.
- **SALIN FILE — "cukup nama depan"** (klarifikasi pemilik: *"bukan, saya biasanya hanya menginput nama depannya saja"*): mencari cukup dengan **nama depan / sebagian nama** file (`lpp` menemukan `LPP TITIP 2612.CSV`, `hrgb` menemukan `HRGBELI2612.CSV`, `md` menemukan `MASTER DC.CSV`) — tidak harus nama lengkap. **Pemisah antar nama kini SEMUA bentuk: koma, titik-koma, baris baru, DAN SPASI** (dulu spasi tidak memisah sehingga `lpp minor hrgbeli` menjadi satu kata kunci panjang yang tidak menemukan apa pun — kini sama sahnya dengan `lpp, minor, hrgbeli`). Keterangan panel, placeholder, dan pesan "tidak ditemukan" diarahkan ke cara pakai itu.

### v1.84 — OTP Telegram khusus OPERATOR; tombol PENGATURAN khusus admin; admin update tanpa OTP

Penyempurnaan v1.83 sesuai masukan pemilik: **persetujuan OTP kini hanya menggerbangi OPERATOR** — **ADMIN memasang pembaruan versi TANPA minta OTP**; tampilan pengaturan **token bot + user id (chat id) Telegram** dipindahkan dari jendela versi ke **jendela PENGATURAN tersendiri yang hanya bisa dibuka admin**; tampilan tombol **UPDATE+OTP** di menu akun **dihapus** (panel "Persetujuan OTP Telegram" di jendela versi ikut dihapus).

- **Menu AKUN**: tombol lama `UPDATE+OTP` dihapus. Tombol baru **PENGATURAN** hanya muncul untuk **admin** (dan hanya di dalam aplikasi Bli) — membuka jendela pengaturan OTP Telegram: isi token bot (dari @BotFather) + chat id (dari @userinfobot) → **SIMPAN** → **UJI KIRIM**. Operator tidak melihat pengaturan itu sama sekali.
- **Update versi untuk OPERATOR** (saat OTP aktif): operator klik update di jendela versi (tombol NPB NYELL, pojok kanan atas; pembaruan manual `update\` maupun repo GitHub) → panel **MINTA OTP** → kode 6 digit masuk ke Telegram pemilik (5 menit, sekali pakai) → masukkan kode → **VERIFIKASI & PASANG** → aplikasi mengunduh, memasang, dan mulai ulang **OTOMATIS**.
- **Update versi untuk ADMIN**: langsung jalan **tanpa OTP** — permintaan dari sesi admin menyertai `role:"admin"`; host memasang serta menawarkan mulai ulang seperti biasa.
- **Gerbang HOST per-peran** (bukan sekadar tampilan): selama OTP aktif, `POST /api/update/apply` tanpa `role:"admin"` wajib kode OTP sah — tanpa itu **403**; operator tidak bisa memasang pembaruan bagaimanapun caranya. `POST /api/otp/config` dan `/api/otp/test` kini **menolak non-admin (403 AdminOnly)** — permintaan operator ditolak host sebelum menyentuh konfigurasi; mengubah konfigurasi yang sudah aktif tetap wajib OTP sah (operator tidak bisa mematikan proteksi diam-diam).
- Pesan OTP di Telegram kini menyebut pemohon lengkap dengan perannya (mis. *"budi (operator)"*) dan tanpa menyebut tombol lama; `POST /api/otp/status` tetap terbuka (tanpa token bot utuh — hanya versi tertutup).
- **Kompatibel mundur**: selama OTP belum dikonfigurasi, semua pengguna (admin/operator) memasang pembaruan seperti biasa tanpa OTP.
- **Uji**: uji alur OTP ditulis ulang untuk model peran — operator ditolak dari pengaturan/uji kirim (403 AdminOnly), apply operator tanpa OTP 403, **apply admin tanpa OTP terpasang**, admin bebas memasang berulang, operator lewat OTP sah, sekali-pakai, jeda anti-spam, ubah konfigurasi aktif (operator 403 / admin tanpa OTP 403 / admin dengan OTP sah), rollback tetap bebas.

### v1.83 — OTP Telegram untuk persetujuan pembaruan + tombol UPDATE+OTP di menu AKUN

Pembaruan versi aplikasi kini **wajib disetujui pemilik lewat kode OTP yang dikirim ke Telegram** — user/operator tidak bisa mengubah aplikasi tanpa persetujuan itu (permintaan: *"jika ada update, minta OTP, OTP masuk ke Telegram saya, dan sesudah approve aplikasi otomatis mengupdate aplikasinya sendiri"*).

- **Alur lengkap**: ada pembaruan (repo GitHub / folder `update\`) → klik update → panel **MINTA OTP** → kode 6 digit masuk ke Telegram pemilik (berlaku 5 menit, sekali pakai) → masukkan kode → host memverifikasi → aplikasi **mengunduh, memasang, dan mulai ulang OTOMATIS** (tanpa konfirmasi tambahan).
- **Gerbang di HOST (bukan sekadar tampilan)**: selama OTP aktif, `POST /api/update/apply` tanpa kode sah ditolak **403** — operator tidak bisa memasang pembaruan bagaimanapun caranya.
- **Endpoint baru**: `POST /api/otp/status` (keadaan), `POST /api/otp/config` (simpan/ubah/nonaktif token bot + chat id — **mengubah konfigurasi yang sudah aktif juga wajib OTP**, operator tidak bisa mematikan proteksi diam-diam), `POST /api/otp/request` (terbit & kirim OTP; jeda anti-spam 30 detik; batal otomatis setelah 5 percobaan salah), `POST /api/otp/test` (uji kirim pesan).
- **Menu AKUN**: tombol baru **UPDATE+OTP** (untuk semua yang sudah login) membuka jendela versi yang kini memuat bagian **Persetujuan OTP Telegram** — admin mengisi token bot (dari @BotFather) + chat id (dari @userinfobot); pengaturan hanya dapat diubah admin. Tombol **PENGGUNA** tetap khusus admin — pembedaan user (Operator) vs admin tetap tegas: peran selalu dibaca dari data akun, bukan dari sesi.
- **Modul baru `src/otp.rs`**: OtpStore (sekali pakai, kedaluwarsa 5 menit, batal setelah 5 salah, jeda anti-spam, perbandingan kode konstan-waktu), klien Bot API Telegram (`ureq` + rustls), pesan OTP memuat pemohon + versi lama → baru. Token bot **tidak pernah** dibalas utuh oleh API (hanya versi tertutup).
- **Rollback tetap tanpa OTP** — jalur pemulihan darurat bila pembaruan bermasalah. Bila Telegram/token rusak hingga terkunci, konfigurasi dapat disunting manual di `%LOCALAPPDATA%\Bli\config.json` saat aplikasi tertutup.
- **Kompatibel mundur**: selama OTP belum dikonfigurasi, perilaku lama berlaku persis sama — pembaruan dari versi sebelumnya ke v1.83 tidak terhalang (OTP diaktifkan SETELAH v1.83 terpasang).
- **Uji**: 76 unit + 2 uji alur OTP (status, konfigurasi terlindungi OTP, gerbang `apply` 403, sekali-pakai, anti-spam, rollback bebas) + seluruh uji API/pembaruan/jembatan lulus tanpa perubahan; golden-vector tetap konsisten.

### v1.82 — Frontend web kini bersumber dari Rust (src/frontend.rs) — statistik bahasa repo didominasi Rust

Menyempurnakan v1.81 (seluruh alat sudah Rust), **file terakhir yang bukan Rust — `assets/index.html` (751 KB) — kini hidup sebagai konstanta Rust** `frontend::INDEX_HTML` di `src/frontend.rs`. Repo menjadi murni berbahasa Rust dan statistik bahasa GitHub tidak lagi didominasi HTML (sebelumnya HTML ~59%, kini Rust mayoritas mutlak — target 50%+ terlampaui jauh):

- **Rantai build identik**: `build.rs` mengekstrak konstanta tersebut lalu mengompresnya menjadi gzip seperti v1.75 — exe menanam versi terkompresi (243 KB, bukan 733 KB) dan halaman tetap tersaji **byte-identik**; `Bli.exe` tidak membesar (diverifikasi: biner utama 0 kemunculan html polos).
- **Sistem pembaruan TIDAK berubah**: paket pembaruan tetap memuat `index.html` — CI menuliskannya dari konstanta lewat bin baru `src/bin/ekstrak-frontend.rs` (`cargo run --release --bin ekstrak-frontend`); pembaruan manual `xxx.html`/`xxx.zip` tetap terpasang seperti biasa ke folder aplikasi.
- **Perkakas ikut dipindahkan**: `apply-bridges` menyuntik jembatan native langsung di dalam `src/frontend.rs` (helper `frontend::replace_html_in_source` — kepala/helper/ujian file utuh, tetap idempoten); `push-ke-github` membaca `npb-version` dari sumber Rust dengan parser resmi host (`update::parse_version`).
- **`.gitattributes` baru**: seluruh `*.rs` dipaksa LF di semua platform — ekstraksi/CI deterministik, tidak lagi tergantung `autocrlf` (dulu checkout Windows membuat index.html di dalam paket ber-CRLF).
- **Verifikasi identitas**: hasil ekstraksi dibandingkan byte-per-byte terhadap `assets/index.html` lama — satu-satunya perbedaan adalah meta `npb-version` v1.81 → v1.82 (naik versi memang disengaja); gzip tertanam terdekompresi identik.
- **Uji**: 67 unit + 99 API + 31 pembaruan + 12 jembatan lulus; 21 skenario golden-vector tetap konsisten; `apply-bridges --check` idempoten.

### v1.75 — Bli lebih ringan (disk + RAM), tanpa menghilangkan fitur

- **index.html tertanam sebagai gzip**: `build.rs` mengompres `assets/index.html` saat build (733 KB → 243 KB); exe menanam versi terkompresi dan **didekompresi hanya saat dibutuhkan** — isi file tidak berubah sama sekali dan tersaji byte-identik. **Bli.exe menyusut ~490 KB** (1,92 MB → ~1,4 MB), `dist/Bli-update.zip` ikut menyusut ~350 KB, dan **setiap folder backup ikut mengecil** (cadangan memuat exe+html yang lebih kecil).
- **Cadangan dibatasi 3 terbaru per jenis** (dulu 10 — bisa memakan 30-40 MB). Fitur rollback **tetap utuh**, hanya riwayatnya lebih pendek (3 tingkat ke belakang). Tombol pembersih backup manual di halaman web tetap ada.
- **`update\ditolak\` dibersihkan otomatis** — hanya 5 file terbaru disimpan (dulu menumpuk tanpa batas).
- **Hemat RAM host**: `parse_version` bekerja langsung pada byte tanpa menyalin isi halaman (dulu 2 salinan penuh ≈ 1,5 MB per panggilan, dipanggil berulang tiap muat halaman), `index.html` kustom dibaca sekali per permintaan (dulu dua kali), dan data tertanam hanya 243 KB (bukan 733 KB mati) di proses.
- **Profil build release**: `opt-level = "z"` (paling kecil) — `lto`, `strip`, `codegen-units = 1` sudah aktif sebelumnya.
- Seluruh 23 uji otomatis lulus; dekompresi gzip diverifikasi **byte-identik** (733.738 byte); alur pembaruan (pasang + cadangan + rollback + pemangkasan `ditolak`) diuji end-to-end tetap berjalan.

### v1.81 — Seluruh alat repo kini 100% Rust (konversi semua file non-Rust)

Melengkapi migrasi mesin (v1.77 LINE00, v1.78 KKSO/DPD/EXPDATE, v1.80 PERUBAHAN), **seluruh skrip pendamping non-Rust dikonversi ke Rust 1:1** — satu bahasa untuk seluruh repo:

- **`scripts/apply-v1-78-bridges.py` → `src/bin/apply-bridges.rs`**: jembatan native v1.78 ke `assets/index.html` — jangkar & perilaku identik (diverifikasi byte-identik terhadap port Python), dijalankan CI lewat `cargo run --bin apply-bridges`.
- **`build-windows.bat` → `src/bin/build-windows.rs`** dan **`push-ke-github.bat` → `src/bin/push-ke-github.rs`**: perilaku & pesan sama (safe.directory, identitas git, `.gitignore` otomatis, sinkron `dist/VERSION.txt`, push aman + mode PENIMPA, `push-log.txt`) — kini lintas-platform dan tanpa ancaman blokir SmartScreen terhadap file .bat. **v1.91 (alat)**: bila push ditolak karena repo GitHub lebih maju (commit `dist: paket pembaruan` buatan Actions), commit itu **dipertahankan lewat merge** (`-X ours`) — PENIMPA (`--force`) hanya untuk riwayat berbeda total, sehingga paket pembaruan otomatis tidak pernah lagi tertimpa dan aplikasi selalu bisa mendeteksi versi terbaru.
- **`test-api.sh` → `tests/api.rs`, `test-update.sh` → `tests/update_flow.rs`**: uji integrasi kini `cargo test` — klien HTTP murni std (tanpa curl), payload JSON via serde_json (tanpa python3), paket ZIP via crate zip; jumlah pemeriksaan setara (99 API + 31 pembaruan).
- **`tests/js/` (6 file) → `src/bin/gen-golden.rs` + `tests/bridge_host.rs`**: skenario golden yang sama dijalankan lewat mesin Rust — mode verifikasi default membandingkan dengan fixture terpasang (CI), `--write` menulis ulang fixture saat skenario ditambah. **Fixture golden tetap referensi sejarah** yang dibangkitkan mesin JS asli; 21 skenario (kkso/dpddup/expdate/perubahan — termasuk input, log, statistik, CSV & XLSX byte-per-byte) terverifikasi identik dengan mesin Rust. Sisi host dari kontrak jembatan (hasil, log, replay progress 13 langkah, fallback 404 host-lama, penerusan error) diuji di `tests/bridge_host.rs`; sisi JS tetap utuh di `index.html` (fallback browser).
- **Struktur crate**: modul host menjadi pustaka (`src/lib.rs`) dengan titik masuk exe tetap di `src/main.rs` — binari & uji memakai mesin lewat crate `bli`.
- **CI berprinsip Rust murni**: job Linux menjalankan `cargo test` penuh + verifikasi golden (menggantikan langkah Node/Python regenerasi); job Windows menjalankan uji unit + build seperti biasa. Node.js & Python tidak dibutuhkan lagi.
- **Total 206 pemeriksaan lulus** (64 unit + 99 API + 31 pembaruan + 12 jembatan) ditambah verifikasi 21 skenario golden.

### v1.80 — Mesin PERUBAHAN FRAC/KDSB/MINOR native (Rust) + golden-vector keempat

Melanjutkan pola port mesin ke native (v1.77 line00, v1.78 kkso/dpd/expdate), **mesin PERUBAHAN — FRAC, KDSB & MINOR (api.processPerubahan, port Python perubahan_frac/kdsb/minor.py) kini punya versi Rust 1:1** (`src/perubahan.rs`) dan endpoint `POST /api/convert/perubahan`:

- **Alur native-dulu yang sama**: di dalam exe, tombol MULAI PROSES ketiga fitur memanggil mesin host dulu (membaca folder `output\YYBLN\prdDD.csv` langsung dari disk — jauh lebih cepat untuk folder prd puluhan hari), lalu menulis ketiga keluaran sendiri: tabel `data\*.csv` ber-BOM, `Perubahan *.csv` ber-BOM, dan `History_*.xlsx`. Bila host tak merespons / folder bukan folder utama / mode browser, halaman lanjut ke mesin JS yang **tetap utuh** (fallback tidak diubah).
- **Penulis XLSX dipindahkan ke Rust**: minimal writer OOXML (ZIP STORE, tanpa timestamp) di-port 1:1 — CRC-32 IEEE, urutan entri ZIP, XML sheet, dan lebar kolom (UTF-16) **byte-exact** dengan `buildXlsx` JS.
- **Golden-vector keempat**: `tests/fixtures/golden-perubahan.json` (7 skenario — frac auto/tanpa Minor.csv/fallback SUMBER/awal bulan, kdsb, minor auto/custom) dibangkitkan langsung dari mesin JS asli (`tests/js/gen-golden-perubahan.js` mengevaluasi blok index.html di Node); uji Rust membandingkan **log, statistik, CSV, dan XLSX byte-per-byte**. (Catatan v1.81: generator & uji tsb. kini berbahasa Rust — `src/bin/gen-golden.rs` + `tests/bridge_host.rs`; golden menjadi referensi beku.)
- **Quirk asli dijaga**: kandidat kolom `DESKRIPSI` (E) memang tidak pernah cocok dengan header prdDD `diskripsi` (I) — deskripsi selalu diisi dari Minor.csv / SUMBER DATA, persis mesin JS/Python sebelumnya. Perilaku "aneh" yang sudah dikenal pengguna tidak berubah.
- **Tes**: cargo test **64** lulus (5 baru), test-api.sh **99** lulus (13 baru untuk endpoint perubahan: fallback folder, proses frac normal, isi file ber-BOM + ZIP, minor tanpa perubahan, tanggal tidak valid).

### v1.79 — File upload KKSO & EXPDATE tersimpan sampai di-upload ulang + STOR dari SUMBER dipakai sama

Sesuai permintaan *"file-file yang dibutuhkan pada fitur kkso dan expdate dibuat tetap menyimpan file yang pernah diupload sampai upload ulang terkecuali file-file yang mengambil dari sumber data, dan di fitur kkso dan expdate storage itu filenya sama saja seperti file stor yang ada di sumber data"*:

- **KKSO — VIRTUAL.csv & ITEM00.csv kini tersimpan** di penyimpanan aplikasi (IndexedDB `settings`, kunci `kkso_kksoVir` / `kkso_kksoItm`) **sampai file lain di-upload**: saat fitur dibuka lagi file langsung terpasang kembali, label input menunjukkan `tersimpan <tanggal> (pulih otomatis)`. Dulu keduanya hilang tiap aplikasi ditutup.
- **EXPDATE — input STORAGE kini memakai file STOR dari slot SUMBER** (file yang **sama** dengan KKSO): slot STOR kini menargetkan `kksoStorInput` **dan** `expStoInput`, jadi diisi otomatis saat fitur dibuka / tombol AMBIL DARI SUMBER, dan upload manual di salah satu fitur otomatis masuk slot STOR + diteruskan ke fitur lainnya. Satu file stor dari sumber data untuk kedua fitur (KKSO membaca kolom `PRDCD`+`QTY`, EXPDATE membaca lokasi+`PRDCD`+`QTY`+`EXP_DATE`).
- **Pengecualian sesuai permintaan**: file yang diambil dari sumber data (slot SUMBER) tidak disimpan ulang di tingkat fitur — slot SUMBER sudah permanen (v1.44/v1.58) dan selalu memuat file terbaru; MSTXHG, LPP, DISP, MASTERDC, MINOR & STOR memang sudah tersimpan permanen lewat slot itu.
- **Pesan jelas bila format tak cocok**: file STOR `.DBF` yang dipakai EXPDATE ditolak dengan penjelasan (mesin expdate memerlukan `STORAGE.csv`) alih-alih error samar.
- Seluruh uji tetap lulus: 59 unit test Rust, 86 test integrasi API end-to-end, test bridge mesin JS vs Rust, dan generator golden-vector tetap deterministik (mesin konversi tidak berubah — perubahan murni plumbing input di UI).

### v1.78 — Mesin native KKSO, DPD DOUBLE & EXPDATE (Rust): tiga fitur pemrosesan pindah dari JavaScript ke host

Melanjutkan pola v1.77 (LINE00), **tiga mesin pemrosesan berikutnya pindah dari JavaScript ke host Rust native** — KKSO (3 laporan `LINE00`/`LINEVIRTUAL`/`RESUME_VIR`, port kkso.prg FoxPro DC G034), MONITORING ID DPD DOUBLE (status DOUBLE/TIDAK URUT/GESER ID + `ID_DPD SEHARUSNYA` + SARAN ROLING TUKAR/PUTAR/PERIKSA) dan EXPDATE (8 laporan umur exp STORAGE & DISPLAY, port expdate.prg):

- **Endpoint baru** `POST /api/kkso/process`, `POST /api/dpddup/process`, `POST /api/expdate/process` (`src/kkso.rs`, `src/dpddup.rs`, `src/expdate.rs` + util bersama `src/jsutil.rs`): menerima seluruh input (teks CSV + tanggal + pspq/rm/fokus; MASTERDC/STOR boleh `.DBF` — dikirim base64, dibaca parser DBF dBase III/VFP native di host).
- **Port 1:1, terbukti identik**: 14 skenario golden-vector (`tests/fixtures/golden-kkso.json` / `golden-dpddup.json` / `golden-expdate.json`) membandingkan keluaran mesin Rust **langsung dengan hasil mesin JavaScript ASLI yang dijalankan di Node** — laporan (isi baris & angka), statistik, catatan, urutan log, dan pesan error. Termasuk semantik JS/FoxPro yang dipertahankan setia: `Number()`/`toFixed` (pembulatan pada nilai biner eksak — 4.35→"4.3", 1.005→"1.00"), `SET EXACT OFF` (prefix), potongan lebar field DBF C(n), natural sort (2 < 10, R2 < R10, 1.5 < 2.5), kunci relasi pertama-menang, dan urutan TYPE_ITEM 677/679/680/691 kkso.prg.
- **Fallback mulus tanpa mode mati** (pola v1.77): di dalam exe mesin native dicoba dulu; host lama (endpoint 404), mode browser biasa, atau host tak merespons → pipeline otomatis lanjut ke mesin JS yang **tetap utuh**. Beda line00: mesin-mesin ini tidak menulis file ke folder data (penulisan laporan tetap oleh `saveOutputs` JS), sehingga tidak ada syarat folder utama — native selalu dipakai di dalam exe.
- **Uji jembatan end-to-end** (`tests/js/test-bridge.js` saat itu; kini `tests/bridge_host.rs` v1.81): CORE CONVERT ASLI dimuat dari index.html di Node dengan stub `location`/`fetch`, ketiga fungsi host dipanggil terhadap server uji Linux sungguhan — hasil dibandingkan lagi dengan golden; fallback browser/host-mati dan penerusan error juga diuji.
- **Jembatan diterapkan lewat CI**: `assets/index.html` terlalu besar untuk diedit lewat antarmuka web GitHub, jadi jembatan JS diterapkan oleh workflow (idempoten, jangkar terverifikasi — sejak v1.81 oleh `src/bin/apply-bridges.rs`) sebelum build, lalu index.html berjembatan dikomit balik ke repo. Mesin JS asli tetap utuh di dalam index.html sebagai fallback browser.
- **Rust share naik 29,4% → 43,1%** dari seluruh baris kode program (host 4.457 → 8.189 baris Rust); total uji 133 → **175 lulus** (59 unit + 86 API + 30 pembaruan).
- Catatan tepi: validasi tanggal file MSTXHG (ala `IF XTG#DATE()` kkso.prg) memakai waktu UTC host — hanya memengaruhi peringatan tanggal file untuk file yang dibuat/diubah 00:00-07:00 waktu lokal WIB; pengolahan data tidak terpengaruh.

### v1.77 — Mesin CONVERT LINE00 native (Rust): pemrosesan berat pindah dari JavaScript ke host

Sejauh ini host Rust hanya menjadi jembatan file; seluruh logika aplikasi berjalan di JavaScript di dalam WebView2. v1.77 memindahkan **pipeline pemrosesan terberat — FITUR CONVERT › PROSES LINE00 (14 langkah, gabung 3 CSV besar + filter + 4 keluaran)** — ke mesin Rust native di dalam host:

- **Endpoint baru `POST /api/convert/line00`** (`src/convert.rs`): menerima teks CSV input + tanggal, menjalankan 14 langkah LINE00 secara native (parse CSV dengan deteksi delimiter `,`/`;`/`tab`/`|`, LEFT JOIN Minor×Lpp×hrgbeli, filter TDKPICK/qty/ptag/pluline00, keterangan ketplu), lalu **menulis keempat file hasil langsung ke folder data** (BOM UTF-8 + CRLF — persis `saveOutputs` lama).
- **Port 1:1, terbukti identik**: perilaku mesin Rust dijaga **uji golden-vector** — keluaran (isi file byte-per-byte, semua 18 angka ringkasan, urutan baris log, pesan error) dibandingkan langsung dengan hasil mesin JavaScript ASLI yang dijalankan di Node pada 5 skenario (normal lengkap, delimiter campur + kolom hilang, qty fallback G034, dan 2 skenario error). Termasuk quirk JS yang dipertahankan setia: `PStr(null)→"None"`, `Math.round` half-up, format ribuan bertitik, `normPlu` buang nol depan.
- **Fallback mulus, tanpa mode mati**: halaman mencoba mesin native hanya bila berjalan di dalam exe; bila host lama (endpoint 404), host tak merespons, atau folder data yang dipilih bukan folder utama host (dicek dari nama folder — balas `fallback:true`), pipeline otomatis lanjut ke mesin JS yang tetap utuh. **Mode browser biasa tidak tersentuh sama sekali.**
- **Hasil nyata**: pengguna tidak melihat perbedaan UI (log langkah 1-14, ringkasan, progress bar tampil sama), tetapi pemrosesan CSV besar (file ritel puluhan ribu baris) berjalan di native code, bukan di JavaScript.
- **Rust share naik 21,6% → 29,4%** dari seluruh baris kode program (host 2.775 → 4.457 baris Rust); total uji 107 → **133 lulus** (39 unit termasuk golden-vector + 64 API + 30 pembaruan).

### v1.76 — Server jauh lebih cepat (cache pintar) + rilis versi otomatis

Hasil pengukuran nyata (Linux, build release, localhost, median 3 run × 200 permintaan per endpoint):

| Operasi | v1.75 | v1.76 | Lebih cepat |
| --- | --- | --- | --- |
| `GET /` (halaman utama 733 KB, bawaan) | 3,57 ms | 1,12 ms | 3,2x |
| `POST /api/versions` | 5,27 ms | 0,13 ms | ±42x |
| `POST /api/versions` (index kustom terpasang) | 3,46 ms | 0,37 ms | 9,4x |
| `POST /api/fs/list` (folder 300 file) | 0,81 ms | 0,55 ms | 1,5x |
| Alur pembaruan (apply + rollback) | 8,2 ms | 2,8 ms | 2,9x |
| Endpoint kecil (ping/config/stat/read/write) | 0,11–0,16 ms | 0,12–0,17 ms | setara |

- **Cache dekompresi html bawaan**: `index.html` tertanam (733 KB) dulu didekompresi ulang pada SETIAP `GET /` dan DUA kali pada SETIAP `/api/versions`; kini didekompresi sekali per jalannya aplikasi lalu dijaga di memori (±0,7 MB RAM — sepele dibanding memori WebView2).
- **Cache `index.html` kustom berbasis mtime**: versi terpasang hanya dibaca ulang bila waktu ubah/ukurannya berubah; pemasangan/rollback pembaruan otomatis membatalkan cache karena file diganti.
- **`/api/versions` tanpa dekompresi**: versi bawaan diparse SEKALI saat pertama dibutuhkan — endpoint cek versi/pembaruan kini sama cepatnya dengan `ping`.
- **`parse_version` jalur cepat**: penyaringan byte pertama sebelum membandingkan jendela penuh.
- **`fs/list` & daftar cadangan hemat syscall**: tipe entri dibaca dari entri daftar direktor (tidak lagi satu `stat` ekstra per file).
- **Rilis versi otomatis di CI**: langkah "naikkan versi web" yang dulu sekali-jalan (v1.74→v1.75, harus diulang manual tiap rilis) diganti sinkronisasi generik — `npb-version` di `assets/index.html` otomatis mengikuti `version` di `Cargo.toml` pada setiap build. `Cargo.toml` kini sumber tunggal nomor versi (1.0.0 → 1.76.0).
- **Perbaikan lain**: `CARA-PAKAI.txt` (cadangan 10 → 3, sesuai kode), uji skrip kini versi-dinamis (tidak terkunci angka v1.71), peringatan kompilasi dibersihkan, file sisa repo dibuang (`push-log.txt`, `Bli-perbaikan-push-github.zip`).
- **Uji**: 26 uji unit + 51 uji integrasi API + 30 uji pembaruan menyeluruh = 107 lulus; type-check penuh target `x86_64-pc-windows-msvc` lulus (target yang sama dipakai CI).

---

## Struktur proyek

```
Bli/
├── src/
│   ├── frontend.rs       FRONTEND WEB NPB NYELL — kini konstanta Rust
│   │                     INDEX_HTML (v1.82; dulu assets/index.html).
│   │                     build.rs mengekstrak + mengompresi gzip
│   │                     saat build; ekstrak-frontend menuliskannya
│   │                     kembali menjadi file index.html bila perlu
│   ├── build.rs          ekstrak konstanta frontend -> gzip saat build
│   │                     (v1.75; sumber pindah ke Rust di v1.82)
│   ├── lib.rs            pustaka host: seluruh modul (v1.81) — dipakai
│   │                     exe, binari alat, dan uji integrasi
│   ├── main.rs            titik masuk + mode uji (Linux)
│   ├── winapp.rs          jendela + WebView2 + dialog folder (khusus Windows)
│   ├── server.rs          server HTTP lokal 127.0.0.1 (tiny_http, 6 thread)
│   │                      + penyaji file statis hasil pembaruan
│   ├── api.rs             implementasi endpoint API jembatan NPB
│   ├── state.rs           keadaan bersama + index.html bawaan (dekompresi gzip)
│   ├── update.rs          sistem pembaruan MENYELURUH (zip multi-file + ganti exe,
│   │                      cadangan, rollback, transaksi aman, pemangkasan)
│   ├── convert.rs         mesin CONVERT LINE00 native (v1.77) — parser CSV,
│   │                      pipeline 14 langkah, port 1:1 dari mesin JS
│   ├── kkso.rs            mesin KKSO native (v1.78; v1.92: 2 laporan
│   │                      LINEVIRTUAL/RESUME_VIR — LINE00 dihapus), port kkso.prg FoxPro
│   ├── dpddup.rs          mesin MONITORING ID DPD DOUBLE native (v1.78) —
│   │                      status, ID_DPD SEHARUSNYA, saran roling
│   ├── expdate.rs         mesin EXPDATE native (v1.78) — 8 laporan umur
│   │                      exp STORAGE & DISPLAY, port expdate.prg
│   ├── itb.rs             mesin ITEM TIDAK BERGERAK native (v1.90) — deteksi
│   │                      stok stagnan Stuck 28/14/7/3 Hari dari TRNH1+
│   │                      TRNH2+MASTERDC+ketplu (port item_tidak_bergerak.py)
│   ├── cache.rs           HAPUS CACHE (v1.93/v1.94, khusus admin) — buka
│   │                      folder data utama + daftar centang yang TIDAK
│   │                      boleh dihapus, sisanya dihapus bersih oleh thread
│   │                      latar dengan progres % per file; fase sampah
│   │                      aplikasi tetap cerdas (paket pembaruan lama,
│   │                      cadangan lama — terbaru tetap, log, cache
│   │                      WebView2, sisa penginstal)
│   ├── perubahan.rs       mesin PERUBAHAN FRAC/KDSB/MINOR native (v1.80) —
│   │                      tabel + hasil CSV ber-BOM + History XLSX (writer
│   │                      ZIP STORE byte-exact), port 1:1 dari mesin JS
│   ├── jsutil.rs          util semantik JS/FoxPro (Number, toFixed eksak,
│   │                      3 dialek parser CSV, parser DBF) + uji unit
│   ├── paths.rs           validasi jalur (anti path-traversal)
│   ├── timefmt.rs         format waktu tanpa dependensi
│   └── bin/               perkakas Rust (v1.81 — seluruh alat repo):
│       ├── apply-bridges.rs   terapkan jembatan native v1.78 di dalam
│       │                     src/frontend.rs (dijalankan CI, idempoten)
│       ├── ekstrak-frontend.rs tulis INDEX_HTML menjadi file index.html
│       │                     (dipakai CI untuk paket dist/Bli-update.zip)
│       ├── gen-golden.rs      generator/verifikator golden-vector mesin
│       │                     (default: verifikasi; --write: tulis ulang)
│       ├── build-windows.rs  bangun Bli.exe release (pengganti .bat)
│       └── push-ke-github.rs unggah kode sumber ke repositori GitHub
│                            (pengganti .bat, perilaku & pesan sama)
├── tests/
│   ├── common/            klien HTTP std + spawner server uji (bersama)
│   ├── api.rs             uji integrasi API (pengganti test-api.sh)
│   ├── update_flow.rs     uji alur pembaruan menyeluruh
│   │                      (pengganti test-update.sh)
│   ├── unduh_flow.rs      9 uji alur unduh GitHub sisi host (v1.96)
│   ├── cek_flow.rs        5 uji alur cek pembaruan tanpa unduh (v1.98)
│   ├── cache_flow.rs      2 uji alur HAPUS CACHE (v1.93/v1.94)
│   ├── otp_flow.rs        2 uji alur persetujuan Telegram
│   ├── deteksi_flow.rs    4 uji alur deteksi pendukung (v1.86-v1.99)
│   ├── perubahan_flow.rs  uji alur PERUBAHAN folder sumber custom (v1.89)
│   ├── itb_flow.rs        4 uji alur ITEM TIDAK BERGERAK (v1.90; 124
│   │                      pemeriksaan — port 4 skrip uji Python referensi)
│   ├── bridge_host.rs     12 uji kontrak jembatan host vs golden
│   │                      (pengganti tests/js/test-bridge.js)
│   └── fixtures/          golden-vector mesin (line00, kkso, dpddup,
│                          expdate, perubahan) — referensi beku
└── .github/workflows/     build otomatis Bli.exe + uji Linux di Actions
```

## Cara kerja singkat

1. Saat dibuka, aplikasi mengikat port **tetap** `127.0.0.1:39271` (agar asal halaman tidak berubah — localStorage/IndexedDB dan izin WebView2 tetap teringat). Bila port dipakai instansi Bli lain, jendela instansi lama difokuskan dan instansi baru menutup sendiri (satu aplikasi saja).
2. Server lokal menyajikan `index.html` di `http://127.0.0.1:39271/?npb=<port>:<token>` dan menyediakan endpoint API (token acak per-jalannya aplikasi). Sejak **v2.7** server diawasi **PENGAWAS (supervisor)**: bila thread accept berhenti karena galat socket sementara (mis. sesudah komputer tidur/bangun), port diikat ulang + pekerja baru dimulai otomatis — server tidak bisa mati permanen, aplikasi tetap terpakai berhari-hari.
3. Jendela aplikasi memuat URL tersebut dengan **WebView2** (mesin render yang tertanam di dalam aplikasi — bukan browser). Sejak **v2.7** ada **denyut jantung tiap 20 detik**: bila proses WebView2 berhenti saat lama menganggur, tampilan dipulihkan otomatis (WebView2 dibangun ulang, data pengguna aman) dan aplikasi **tidak lagi close sendiri**; kepanikan di loop jendela ditangkap, aplikasi tetap terbuka. Target memori WebView2 otomatis **LOW saat jendela idle** (RAM tetap ringan) dan **NORMAL saat dipakai lagi**. Sejak **v2.8** jalan keluar aplikasi tinggal SATU — tombol tutup asli pengguna: jendela yang hancur tak terduga dibangun ulang otomatis di dalam loop yang sama, loop yang menggantung dilepaskan oleh **watchdog** (proses WebView2 milik aplikasi dihentikan lalu tampilan dipulihkan), dan pengawas server sendiri kini anti-panik.
4. Skrip jembatan `npbNative` di dalam index.html mendeteksi parameter `npb` dan otomatis memakai API aplikasi untuk semua operasi file.

### Endpoint API yang diimplementasikan

| Endpoint | Fungsi |
| --- | --- |
| `POST /api/config`, `POST /api/release` | status/lupakan folder data utama |
| `POST /api/pick` | dialog folder Windows (`main`) / folder aplikasi langsung (`src`) |
| `POST /api/fs/stat`, `/api/fs/list` | status & daftar isi |
| `POST /api/fs/read` | baca file (+ header `X-Mtime`) |
| `PUT /api/fs/write?root=&path=` | tulis file (isi mentah) |
| `POST /api/fs/mkdir`, `/api/fs/touch`, `/api/fs/remove` | buat folder/file, hapus |
| `POST /api/update/download` | v1.96 — unduh paket pembaruan GitHub DI SISI HOST: kunci commit SHA (api.github.com), ambil VERSION.txt + Bli-update.zip dari commit yang sama, validasi versi zip sebelum menulis ke `update\Bli-update.zip` (memperbaiki zip basi dari CDN) |
| `POST /api/update/check` | v1.98 — cek versi repo DI SISI HOST tanpa mengunduh paket: SHA-pinned + cadangan raw/HEAD; `{ok, current, repoVersion, newer, via}` — dipakai cek otomatis saat aplikasi dibuka & tombol CEK PEMBARUAN GITHUB |
| `POST /api/versions`, `/api/update/apply`, `/api/rollback` | sistem versi & pembaruan menyeluruh (apply operator wajib persetujuan tombol bila aktif, v1.83–v1.87) |
| `POST /api/otp/status`, `/api/otp/config`, `/api/otp/request`, `/api/otp/test` | persetujuan Telegram ber-tombol APPROVE/REJECT untuk pembaruan (v1.83; tombol tanpa kode v1.87) |
| `POST /api/deteksi/status` | deteksi aplikasi pendukung (WebView2, Visual C++ Redistributable, Rust, Git — sesuai kebutuhan repo) — sekali jalan, hasil tersimpan di komputer; `{"paksa":true}` = cek ulang; memuat `memasang` + `pasangOtomatis` (v1.86–v1.88) |
| `POST /api/deteksi/pasang` | nyalakan pemasangan otomatis satu alat pendukung — tombol COBA PASANG LAGI (v1.87) |
| `POST /api/restart` | mulai ulang aplikasi |
| `POST /api/log` | catat ke `error-log.txt` |
| `POST /api/convert/line00` | mesin CONVERT LINE00 native (v1.77) |
| `POST /api/kkso/process`, `/api/dpddup/process`, `/api/expdate/process` | mesin native KKSO / ID DPD DOUBLE / EXPDATE (v1.78) |
| `POST /api/itb/process` | mesin native ITEM TIDAK BERGERAK (v1.90/v2.6) — deteksi stok stagnan Stuck 28/14/7/3 Hari dari TRNH1+TRNH2+MASTERDC+ketplu (struktur plu,ket — depo = nilai KET); laporan utama 12 kolom + history 41 kolom |
| `POST /api/cache/preview` | HAPUS CACHE (v1.94, khusus admin 403 AdminOnly) — pratinjau isi FOLDER DATA UTAMA yang sebelumnya dipilih (entri + jumlah file + ukuran) untuk dialog centang "TIDAK boleh dihapus" |
| `POST /api/cache/clean` | HAPUS CACHE (v1.93/v1.94, khusus admin 403 AdminOnly) — gaya baru `{keep:[nama yang TIDAK boleh dihapus], sampahAplikasi}` menjalankan pekerjaan latar: anak folder data yang tidak dilindungi dihapus bersih + sampah aplikasi (cadangan TERBARU tetap agar rollback bisa); gaya lama `{role}` tetap sinkron dengan laporan v1.93 |
| `POST /api/cache/progress` | HAPUS CACHE (v1.94, khusus admin 403 AdminOnly) — status pekerjaan latar: persentase per file, fase, item yang sedang dihapus, laporan lengkap saat selesai (dipantau notif % di frontend) |
| `GET /api/ping`, `POST /api/focus` | identifikasi & fokus instansi (tanpa token) |
| `GET /<file>` | penyaji file statis hasil pembaruan (aset dilindungi blacklist) |

Keamanan: server hanya mendengar di `127.0.0.1`, semua endpoint (kecuali ping/focus) wajib membawa token `X-NPB-Token`, semua jalur file divalidasi (tolak `..`, `:`, jalur absolut), dan file sistem host tidak disajikan ke halaman.

## Pengujian

Lima lapis uji otomatis — semuanya `cargo test`, tanpa dependensi eksternal (curl/python3/node tidak dibutuhkan lagi, v1.81):
- **112 uji unit** (`cargo test --lib`) — parsing versi, validasi jalur, cache html bawaan/kustom (v1.76), pemuatan paket ZIP (deteksi folder induk, tolak jalur terlarang/traversal, deteksi exe + validasi MZ), mesin CONVERT LINE00 native (v1.77), mesin native v1.78/v1.80 (KKSO, DPD DOUBLE, EXPDATE, PERUBAHAN + util JS/FoxPro), v1.83: OTP (terbit/verifikasi sekali-pakai, kedaluwarsa, jeda anti-spam, mask token), v1.86/v1.87: deteksi pendukung (simpanan, versi WebView2, URL penginstal resmi, aset Git, perbarui simpanan pasca-pasang) + persetujuan tombol (tekan APPROVE/REJECT, keyboard JSON, parse callback getUpdates), v1.88: pencarian `vcruntime140.dll`/`vcruntime140_1.dll` di folder, v1.89: validasi kunci root custom (`is_custom_root_key`) + pendaftaran root `custom<N>` (`register_custom_root`), v1.90: mesin ITEM TIDAK BERGERAK (`hitung_stuck`, URUTAN_STUCK kronologis, `baca_tglupd`, NaN-safe), v1.93: HAPUS CACHE (`bersihkan_di` — cadangan terbaru selamat, Local Storage/IndexedDB tidak disentuh, idempoten), v1.94: pekerjaan latar HAPUS CACHE (`mulai` — keep-list dipertahankan tanpa peduli huruf besar/kecil, progres berakhir 100%, validasi nama + tolak sibuk), v1.95: regresi bug beranda (`test_menu_utama_menyembunyikan_semua_layar_fitur` — semua layar fitur wajib disembunyikan chromeHide & dikenal switchTab), v1.96: unduhan GitHub sisi host (`normalize_repo` URL/.git/SCP/segmen jahil, `versi_teks_sah`, `bandingkan_versi` numerik per segmen, `url_host`, kestabilan nama fallback paket) — termasuk uji golden-vector byte-per-byte terhadap referensi mesin JavaScript asli (fixture beku).
- **99 uji integrasi API** (`cargo test --test api`) — seluruh kontrak endpoint terhadap perilaku yang diharapkan index.html (termasuk mesin native v1.77–v1.80: line00, perubahan, kkso, dpddup, expdate).
- **31 uji pembaruan menyeluruh** (`cargo test --test update_flow`) — paket ZIP multi-file, penyajian statis, penggantian host exe, penolakan exe palsu, rollback penuh (host exe kembali identik), pembersihan versi bawaan.
- **9 uji alur unduh GitHub sisi host** (`cargo test --test unduh_flow`, v1.96) — server GitHub TIRUAN (tiny_http di 127.0.0.1, lewat `BLI_GH_API_BASE`/`BLI_GH_RAW_BASE`): unduh sukses (kunci SHA → VERSION.txt + zip dari commit sama → validasi → `update\Bli-update.zip` → apply terpasang → versi aktif berubah), zip BASI (VERSION.txt ≠ isi zip) ditolak 400 "belum konsisten" SEBELUM menyentuh `update\`, versi tidak naik (sama/lebih lama) ditolak 400, paket lama DIGANTI + sisa `.npbtmp` dibersihkan, alamat repo jahil ditolak tanpa menyentuh jaringan, repo 404 → pesan syarat PUBLIC, zip hilang → pesan paket tidak ditemukan, JALUR CADANGAN raw/HEAD saat api.github.com menjawab 403 batas laju (paket lebih baru diterima via `@HEAD`; paket sama-dengan-aktif tetap ditolak).
- **5 uji alur cek pembaruan tanpa unduh** (`cargo test --test cek_flow`, v1.98) — server GitHub tiruan dengan konfigurasi TERUBAH-SAAT-UJI (Arc<Mutex>): versi repo lebih baru → `newer:true` via `@SHA`, versi SAMA dengan aktif (nomornya diambil dinamis dari `/api/versions`) dan versi lebih lama → `newer:false`, alamat repo jahil → 400 tanpa menyentuh jaringan, api.github.com 403 → jalur cadangan `@HEAD` + catatan, repo 404 → pesan syarat PUBLIC. Ditambah uji fungsional Node untuk logika frontend `ghFetchVer`/`ghAutoCheck`/`ghToastTampil` (fungsi asli diekstrak dari `src/frontend.rs`; 16 pemeriksaan: host dipakai bila ada, fallback raw/HEAD, senyap tanpa repo/dalam jeda 12 jam/bukan lebih baru/host gagal, notif tampil + stempel cek tercatat, klik isi membuka jendela versi, X menutup tanpa membuka).
- **12 uji jembatan host** (`cargo test --test bridge_host`) — kontrak jembatan native vs golden (hasil identik, log, replay progress, fallback 404 host-lama, penerusan error mesin).
- **6 uji alur ITEM TIDAK BERGERAK** (`cargo test --test itb_flow`, v1.90→v2.6; 154 pemeriksaan) — port lengkap 4 skrip uji Python referensi: layout 12 kolom & sumber field (masterdc/ketplu/trnh), koreksi lt-masterdc + depo + filter ptag R/r + gross acost kosong, cell stok KOSONG NaN-safe + URUTAN_STUCK kronologis (stock31 memutus run), TGLUPD dinamis (3 format + kosong) + file TRNH tunggal lengkap, MASTERDC versi DBF, normalisasi PLU ketplu (v2.5) + depo = nilai KET struktur plu,ket (v2.6: nilai KET, ket kosong → Y, PLU tidak ada → N, ketplu tanpa kolom PLU → 400).
- **2 uji alur HAPUS CACHE** (`cargo test --test cache_flow`, v1.93+v1.94; 48 pemeriksaan) — v1.93: gerbang peran (operator 403 AdminOnly tanpa menghapus apa pun), laporan 6 kategori, file sampah terhapus, cadangan TERBARU selamat (rollback tetap bisa), file inti (Bli.exe/index.html/installed-files.json) selamat, log dikosongkan, idempoten. v1.94: pratinjau folder data utama (entri + ukuran + folder dulu), gerbang admin di preview/clean/progress, nama keep jahil (`../`, `a/b`) ditolak 400, keep-list dipertahankan TANPA peduli huruf besar/kecil, sisanya dihapus bersih, folder data itu sendiri tetap ada, sampah aplikasi ikut dibersihkan (cadangan terbaru selamat), laporan 7 kategori + daftar dipertahankan, progres berakhir fase selesai/100%, panggilan gaya lama tetap sinkron.
- **2 uji alur persetujuan tombol** (`cargo test --test otp_flow`, v1.83→v1.87) — status, konfigurasi pertama bebas lalu terlindungi persetujuan, gerbang `update/apply` (403 OtpRequired/OtpPending/OtpRejected), tombol APPROVE → pemasangan operator, sekali pakai, tombol REJECT menolak, jeda anti-spam 429, ubah konfigurasi aktif lewat APPROVE, rollback tetap bebas.
- **4 uji alur deteksi pendukung** (`cargo test --test deteksi_flow`, v1.86–v1.99) — daftar 4 alat sesuai kebutuhan repo, termasuk Visual C++ Redistributable x64, tanpa Node.js + notifikasi terbentuk, simpanan deteksi.json dibuat di komputer, panggilan kedua membaca simpanan ("sekali saja"), `paksa:true` memaksa cek ulang, simpanan versi lama dideteksi ulang, endpoint `deteksi/pasang` menolak anggun di Linux (400 PasangWindowsSaja). v1.99: `uji_deteksi_notif_sekali_lintas_pembaruan` — notif sekali saja (`kurangBaru` → `deteksi/ack` → senyap), **tetap senyap setelah simulasi PEMBARUAN APLIKASI** (deteksi ulang terjadi tetapi daftar "sudah dilaporkan" dibawa), alat baru hilang → notif sekali lagi, ack id jahil ditolak tanpa sisa.
- **Verifikasi golden-vector** (`cargo run --bin gen-golden`) — 21 skenario (input, log, statistik, CSV & XLSX byte-per-byte) dibandingkan dengan fixture; dijalankan CI Linux sebelum `cargo test`.

Kode Windows tervalidasi type-check penuh terhadap target `x86_64-pc-windows-msvc` (dipakai CI) dan `x86_64-pc-windows-gnu`.

## Lisensi & aturan kepemilikan (ownership)

Aplikasi web NPB NYELL adalah milik pembuatnya. Kode host Bli dibuat untuk keperluan pengguna aplikasi tersebut.

Sejak **v2.7** (permintaan pemilik: "tolong untuk isi pada repo diberi aturan owner ship") kepemilikan repo ditulis menjadi aturan resmi:

- **`.github/CODEOWNERS`** — seluruh jalur (`*`) diwajibkan ditinjau/disetujui pemilik `@b6296475-cpu` sebelum perubahan bisa digabung; komit CI hanya menulis paket pembaruan (dist/, Bli.exe, frontend sinkron versi).
- **`LICENSE`** — seluruh isi repo (kode host Rust, frontend NPB NYELL, alur CI, paket pembaruan, dokumentasi, konfigurasi build) adalah milik pemilik repo; semua hak dilindungi (All rights reserved); tidak boleh dipakai/disalin/diubah/dibagikan pihak lain tanpa izin tertulis pemilik.

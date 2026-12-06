# PRODUCT REQUIREMENTS DOCUMENT (PRD): Achlys Mode

**Versi:** 1.0.0  
**Status:** Initial Product Specification (Structured & Filtered)  
**Platform:** Windows Desktop  
**Arsitektur:** Offline-first, Local-only  
**Kategori:** Gaming Optimization & Background Resource Management  

> Dokumen terkait: [AGENTS.md](AGENTS.md) | [DESIGN.md](DESIGN.md) | [UI_SPEC.md](docs/UI_SPEC.md) | [ARCHITECTURE.md](docs/ARCHITECTURE.md) | [SAFETY_AND_RECOVERY.md](docs/SAFETY_AND_RECOVERY.md) | [DATABASE.md](docs/DATABASE.md) | [TESTING_AND_ROADMAP.md](docs/TESTING_AND_ROADMAP.md)

---

## 1. Product Overview

### 1.1 Deskripsi Produk

Achlys Mode adalah aplikasi desktop Windows yang dirancang untuk membantu pengguna mengoptimalkan pengalaman bermain game melalui pengelolaan sumber daya sistem, pengurangan gangguan, pemantauan performa, dan pengelolaan aplikasi latar belakang.

Achlys Mode mengadopsi konsep Game Turbo atau Game Space pada perangkat mobile, tetapi diimplementasikan untuk lingkungan Windows. Aplikasi tidak bertujuan melakukan overclocking, modifikasi kernel, atau manipulasi proses game. Fokus utamanya adalah memberikan kontrol optimasi yang aman, ringan, transparan, dan dapat dikembalikan.

### 1.2 Visi Produk

Menjadi aplikasi gaming utility Windows yang ringan, aman, mudah digunakan, dan tidak mengorbankan stabilitas sistem demi peningkatan performa.

### 1.3 Prinsip Utama

1. Performance without compromise.
2. Safety over aggressive optimization.
3. Offline-first and local-only.
4. User control and transparency.
5. Reversible system changes.
6. Minimal resource consumption.

---

## 2. Target Pengguna

- Gamer dengan laptop atau PC berspesifikasi rendah hingga menengah.
- Pengguna Windows yang sering menjalankan banyak aplikasi sekaligus.
- Gamer yang menggunakan Discord, OBS, Steam, dan aplikasi komunikasi lainnya.
- Pengguna yang ingin mengurangi gangguan notifikasi ketika bermain.
- Pengguna yang menginginkan monitoring performa tanpa software monitoring yang berat.

### 2.1 Target Sistem

| Komponen | Target |
|---|---|
| OS utama | Windows 11 x64 |
| OS tambahan | Windows 10 x64 (best effort) |
| Arsitektur | x64 |
| Internet | Tidak diperlukan |
| Database | SQLite |
| Instalasi | Desktop installer |
| Driver khusus | Tidak diperlukan |
| Hak administrator | Hanya jika operasi tertentu benar-benar memerlukannya |

Windows 10 tetap menjadi target kompatibilitas teknis, dengan catatan bahwa dukungan dan pembaruan keamanan OS mengikuti kebijakan Microsoft.

---

## 3. Technology Stack & Arsitektur Lokal

| Komponen | Teknologi |
|---|---|
| Desktop Framework | Tauri 2 |
| Backend | Rust |
| Frontend | React |
| Language | TypeScript |
| Styling | Tailwind CSS |
| Database | SQLite |
| System Monitoring | Windows API + sysinfo |
| Serialization | Serde |
| Logging | Tracing |
| Async Runtime | Tokio (jika diperlukan) |
| Build | Tauri CLI |

Alasan pemilihan teknologi:
- **Rust:** performa tinggi, memory safety, cocok untuk operasi level sistem, serta menghindari runtime berat.
- **Tauri 2:** ukuran aplikasi relatif kecil, memakai WebView2 bawaan Windows, integrasi langsung dengan Rust backend.
- **SQLite:** database lokal tanpa server, tanpa internet, cocok untuk menyimpan konfigurasi, snapshot, dan riwayat sesi.

**Offline Architecture:** Achlys Mode tidak memakai cloud server, backend hosting, akun pengguna, Firebase, Supabase, MySQL, atau PostgreSQL, serta tidak memerlukan koneksi internet untuk fitur utama. Database disimpan secara lokal pada `%LOCALAPPDATA%/AchlysMode/data/achlys.db`.

---

## 4. Core Features

Detail implementasi keselamatan dan alur sistem berada di [docs/SAFETY_AND_RECOVERY.md](docs/SAFETY_AND_RECOVERY.md) dan [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md).

### 4.1 Game Launcher & Library

Mengelola game yang akan dioptimalkan (tidak harus berasal dari Steam atau launcher tertentu):
- Menambahkan game secara manual dengan memilih executable `.exe`.
- Menyimpan lokasi instalasi game dan menghubungkannya dengan profil optimasi.
- Menghapus game dari library.
- Menjalankan game melalui Achlys Mode dan mendeteksi game yang sedang berjalan.

### 4.2 Adaptive Game Detection

Sistem mendeteksi game yang berjalan dan menentukan profil keamanan serta optimasi yang sesuai menggunakan:
- Process name dan executable path.
- Publisher signature (jika tersedia).
- Game identity, status proses, dan profil yang terhubung.

Nama file `.exe` saja tidak cukup untuk menentukan identitas dan tingkat kepercayaan sebuah game.

### 4.3 Adaptive Safety Engine

Menentukan tindakan yang boleh dan tidak boleh dilakukan Achlys Mode melalui tiga tingkat kebijakan:

- **Competitive Profile:** monitoring read-only, tidak memanipulasi proses game, tidak melakukan DLL injection, overlay nonaktif secara default sampai kompatibilitas teruji, tidak mengubah sistem anti-cheat.
- **Standard Profile:** mengizinkan optimasi Windows yang telah divalidasi, pengelolaan aplikasi latar belakang secara selektif, power plan (jika didukung), dan overlay (jika kompatibel).
- **Unknown Profile:** monitoring saja, tidak menjalankan optimasi otomatis, overlay dinonaktifkan, meminta keputusan pengguna sebelum tindakan tambahan yang berisiko.

**Invariant keamanan mutlak untuk semua profil:**
- Tidak ada memory manipulation.
- Tidak ada DLL injection maupun driver injection.
- Tidak ada game process hooking.
- Tidak ada modifikasi anti-cheat maupun penghentian paksa layanan keamanan.

Kebijakan internal Achlys bukan sertifikasi atau jaminan kompatibilitas resmi dari developer game.

### 4.4 Gaming Mode

Pusat pengelolaan optimasi saat game berjalan dengan opsi aktivasi manual, aktivasi otomatis saat game terdeteksi, atau hybrid activation, pemilihan profil optimasi, pengaturan fitur individual, dan automatic restoration setelah sesi berakhir.

Status wajib Gaming Mode: `Inactive`, `Preparing`, `Active`, `Suspended`, `Restoring`, `Error`.

### 4.5 Focus & Notification Management

Mengurangi gangguan selama bermain melalui integrasi Windows Do Not Disturb / pengaturan notifikasi yang didukung, aktivasi Focus otomatis, pemulihan pengaturan sebelumnya, serta pengecualian aplikasi yang diizinkan tetap memberi notifikasi.

Discord harus tetap dapat digunakan untuk voice chat dan komunikasi. Achlys tidak boleh mematikan layanan notifikasi Windows secara paksa atau mengubah konfigurasi Discord tanpa izin.

### 4.6 Background App Optimization

Mengidentifikasi aplikasi berprioritas rendah dan membantu mengurangi penggunaan resource tanpa memicu risiko stabilitas:

| Kategori | Perilaku |
|---|---|
| Protected Apps | Tidak diubah |
| Essential System | Tidak diubah |
| Low Priority | Dapat direkomendasikan untuk ditutup |
| Background Apps | Dapat dievaluasi |
| Unknown Apps | Tidak diubah otomatis |

Tingkatan tindakan:
- **Level 1 (Detection):** mengidentifikasi aplikasi berjalan, mengukur CPU dan memori, menampilkan kandidat yang tidak diperlukan.
- **Level 2 (Recommendation):** merekomendasikan aplikasi untuk ditutup dan meminta persetujuan pengguna.
- **Level 3 (Safe Optimization):** meminta aplikasi menutup secara normal dengan metode pengelolaan yang aman dan teruji.
- **Level 4 (Force Termination):** tidak pernah dijalankan sebagai optimasi otomatis, dilarang pada aplikasi protected maupun essential, dan jika kelak tersedia wajib meminta tindakan eksplisit pengguna beserta peringatan risiko.

Achlys tidak boleh menganggap semua aplikasi yang memakai RAM sebagai aplikasi yang harus dihentikan.

### 4.7 Protected Apps / Whitelist

Melindungi aplikasi penting agar tetap berjalan selama Gaming Mode aktif (contoh bawaan: Discord, OBS Studio, Steam, Riot Client, aplikasi komunikasi lainnya). Aplikasi terlindungi tidak dihentikan otomatis, tidak dibatasi agresif, tidak diubah prioritasnya tanpa izin, dan dapat diatur pengguna lewat Settings.

### 4.8 Performance Monitoring

Menampilkan informasi performa sistem secara real-time: CPU Usage, RAM Usage, GPU Usage, VRAM Usage, CPU Temperature (jika sensor tersedia), GPU Temperature (jika sensor tersedia), serta FPS (hanya jika metode pengukuran kompatibel dan dapat diandalkan).

Persyaratan monitoring:
- Overhead minimal; data sementara disimpan di memori dan **tidak menulis ke SQLite setiap detik**.
- Sensor yang tidak tersedia tidak boleh menyebabkan crash.
- FPS tidak boleh ditampilkan sebagai angka estimasi yang seolah-olah akurat.

### 4.9 Performance Profiles

- **Eco Mode:** memprioritaskan efisiensi daya, tanpa optimasi agresif, cocok untuk laptop dengan baterai.
- **Balanced Mode:** keseimbangan daya dan performa, menjadi profil default.
- **Performance Mode:** memprioritaskan responsivitas sistem, dapat memakai power plan Windows yang sesuai dengan mempertimbangkan temperatur dan daya.

Tidak ada jaminan bahwa perubahan power plan akan meningkatkan FPS pada setiap perangkat.

### 4.10 Gaming Overlay

Overlay merupakan jendela eksternal always-on-top terpisah (bukan bagian dari proses rendering game, tanpa DLL injection atau hooking). Menyediakan toggle ON/OFF global dan per-game, posisi, transparansi, serta pilihan informasi (CPU, RAM, GPU, VRAM, temperatur jika tersedia, FPS jika kompatibel).

Status overlay: `Disabled`, `Enabled`, `BlockedBySafety`, `TemporarilySuspended`. Default global adalah `OFF`, dan Adaptive Safety berhak menonaktifkan sementara overlay yang belum terverifikasi kompatibilitasnya.

### 4.11 Game Session Manager

Mengelola siklus sesi gaming (nama game, waktu mulai, durasi, waktu selesai, profil, ringkasan penggunaan resource) serta mendeteksi penutupan game untuk memicu proses restoration.

### 4.12 Automatic Restore & Recovery

Setiap optimasi yang mengubah pengaturan Windows mengikuti 5 langkah: membaca kondisi awal, menyimpan snapshot, menjalankan perubahan, memverifikasi hasil, dan memulihkan kondisi sebelumnya setelah sesi selesai.

Recovery bersifat **conditional**: Achlys tidak boleh menimpa perubahan yang dilakukan pengguna secara manual setelah optimasi berjalan. Jika aplikasi crash, snapshot tetap tersedia di SQLite agar saat aplikasi dibuka kembali pengguna dapat memeriksa dan memulihkan hanya perubahan yang masih menjadi tanggung jawab Achlys.

---

## 5. User Interface & Navigation (Antislop-Filtered)

Seluruh layar UI dirancang mengikuti arah visual [DESIGN.md](DESIGN.md) dan spesifikasi lengkap [docs/UI_SPEC.md](docs/UI_SPEC.md) agar bebas dari pola template generik:
- Setiap layar dibangun di sekitar **satu keputusan utama pengguna**, bukan shell dashboard seragam.
- **Navigasi Tauri Desktop** mengelompokkan tujuan ke dalam tiga kelompok (*Control*, *Diagnostics*, *System*), memiliki mode collapse dan drawer responsif untuk jendela sempit (`< 768px`), serta bebas tautan mati (R-24, R-26).
- **Kelengkapan State (R-27):** setiap tampilan data menyediakan state `Empty`, `Loading`, `Error`, serta state khusus seperti `Sensor unavailable` dan `Recovery needed`.

Ringkasan 6 tampilan utama dan 1 jendela overlay:
1. **Cockpit (Dashboard):** Status Gaming Mode (6 state), game aktif, status Adaptive Safety dan Overlay, metrik real-time (CPU, RAM, GPU) dengan fallback jujur, serta tombol aksi utama aktivasi atau pemulihan.
2. **Game Library:** Daftar game terkelola, ikon/placeholder, path `.exe`, profil keselamatan & performa, toggle overlay per-game, tombol `Launch & Activate`, `Add Game (.exe)`, dan `Configure`.
3. **Gaming Mode:** Konfigurasi perilaku aktivasi, Focus Mode / Windows DND, Performance Profile, inspeksi & persetujuan Background App Optimization (5 kategori), Protected Apps whitelist, dan kontrol Auto Restore / snapshot.
4. **Performance Monitor:** Grafik yang menjawab pertanyaan spesifik (CPU, RAM, GPU, VRAM, Temperature jika tersedia, FPS hanya jika valid) serta ringkasan Session History.
5. **Overlay Settings:** Global toggle (`OFF` default), per-game toggle, kontrol posisi dan transparansi (minimum opasitas 85% agar lolos kontras R-25), pemilihan metrik, dan indikator `BlockedBySafety`.
6. **Settings:** Perilaku startup, Default Gaming Profile, kebijakan Adaptive Safety, informasi & lokasi database SQLite, backup/reset konfigurasi, logging & Audit Log viewer, serta versi aplikasi.
7. **External Gaming Overlay Window:** Jendela always-on-top terpisah yang menampilkan metrik terpilih di atas scrim gelap kontras tinggi.

---

## 6. Database Design & System Architecture (Ringkasan)

- **Database:** SQLite lokal (`games`, `game_profiles`, `app_settings`, `overlay_settings`, `safety_policies`, `protected_apps`, `optimization_rules`, `session_logs`, `system_snapshots`, `audit_logs`). Detail skema dan aturan integritas berada di [docs/DATABASE.md](docs/DATABASE.md).
- **Arsitektur & Execution Flow:** `Game Detection Engine -> Adaptive Safety Engine -> Policy Validation -> Optimization Execution Engine -> System Verification -> Audit Logging -> Recovery Manager`. Detail modul Rust, Tauri IPC, dan persyaratan non-fungsional berada di [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md).

---

## 7. Non-Functional Requirements

- **Performance:** konsumsi resource minimal, tidak ada polling yang tidak perlu, interval monitoring dapat dikonfigurasi, UI tidak memblokir main thread.
- **Reliability:** tidak crash saat sensor hilang atau game ditutup mendadak, pemulihan tetap jalan setelah restart/crash, kegagalan satu modul tidak meruntuhkan aplikasi.
- **Compatibility:** Windows 11 target utama, Windows 10 best effort, kompatibilitas per-game diuji, tanpa klaim kompatibilitas penuh atas semua anti-cheat.
- **Privacy:** local-only, no telemetry by default, tanpa sistem akun dan tanpa ketergantungan cloud.

---

## 8. MVP Scope, Testing, Risks & Roadmap

Seluruh rincian cakupan `P0 Core MVP`, `P1 Advanced Optimization`, `P2 Enhancement`, skenario pengujian (termasuk Valorant + Riot Vanguard, Roblox, dan perangkat RAM 4 GB / 8 GB), matriks risiko, serta 5 fase roadmap terdokumentasi di [docs/TESTING_AND_ROADMAP.md](docs/TESTING_AND_ROADMAP.md).

---

## 9. Final Product Decisions & Definition

| Aspek | Keputusan |
|---|---|
| Product Name | Achlys Mode |
| Platform | Windows Desktop (Windows 11 x64 utama, Windows 10 best effort) |
| Framework & Stack | Tauri 2, Rust backend, React + TypeScript + Tailwind CSS frontend |
| Database | SQLite lokal (offline-first, tanpa internet) |
| Gaming Mode | Adaptive (`Inactive`, `Preparing`, `Active`, `Suspended`, `Restoring`, `Error`) |
| Safety Strategy | Adaptive Safety (`Competitive`, `Standard`, `Unknown`) |
| Overlay | Eksternal always-on-top, opsional, default `OFF`, kontrol global & per-game |
| Discord | Protected App secara default |
| Background Apps | Selective Optimization dengan kategori terlindungi |
| Restoration | Automatic, conditional, crash-safe |
| Kernel Driver / DLL Injection / Memory Manipulation | Dilarang mutlak |

**Definisi Produk:** Achlys Mode bukan RAM Cleaner, bukan overclocking utility, dan bukan aplikasi yang mematikan layanan Windows secara agresif. Achlys Mode adalah **Windows Gaming Optimization & Background Resource Management Utility** yang mengutamakan:
1. Stabilitas sistem.
2. Keamanan dan kompatibilitas game.
3. Pengelolaan aplikasi latar belakang.
4. Pengurangan gangguan.
5. Monitoring performa.
6. Optimasi performa yang terukur.

**End of PRD: Achlys Mode v1.0.0**

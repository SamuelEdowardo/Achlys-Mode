# PRODUCT REQUIREMENTS DOCUMENT (PRD)
# Achlys Mode

**Versi:** 1.0.0  
**Status:** Initial Product Specification  
**Platform:** Windows Desktop  
**Arsitektur:** Offline-first, Local-only  
**Kategori:** Gaming Optimization & Background Resource Management

---

## 1. Product Overview

### 1.1 Deskripsi Produk

Achlys Mode adalah aplikasi desktop Windows yang dirancang untuk membantu pengguna mengoptimalkan pengalaman bermain game melalui pengelolaan sumber daya sistem, pengurangan gangguan, pemantauan performa, dan pengelolaan aplikasi latar belakang.

Achlys Mode mengadopsi konsep Game Turbo atau Game Space pada perangkat mobile, tetapi diimplementasikan untuk lingkungan Windows.

Aplikasi tidak bertujuan melakukan overclocking, modifikasi kernel, atau manipulasi proses game. Fokus utamanya adalah memberikan kontrol optimasi yang aman, ringan, transparan, dan dapat dikembalikan.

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
| OS tambahan | Windows 10 x64, best effort |
| Arsitektur | x64 |
| Internet | Tidak diperlukan |
| Database | SQLite |
| Instalasi | Desktop installer |
| Driver khusus | Tidak diperlukan |
| Hak administrator | Hanya jika operasi tertentu benar-benar memerlukannya |

Windows 10 tetap dapat menjadi target kompatibilitas teknis, tetapi dukungan dan pembaruan keamanan OS mengikuti kebijakan Microsoft.

---

## 3. Technology Stack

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
| Async Runtime | Tokio jika diperlukan |
| Build | Tauri CLI |

### 3.1 Alasan Pemilihan Teknologi

**Rust**
- Performa tinggi.
- Memory safety.
- Cocok untuk system-level operations.
- Mengurangi ketergantungan runtime berat.

**Tauri 2**
- Ukuran aplikasi relatif kecil.
- Menggunakan WebView2 pada Windows.
- Integrasi frontend dan backend Rust.
- Mendukung pembuatan aplikasi desktop.

**SQLite**
- Database lokal.
- Tidak membutuhkan server.
- Tidak membutuhkan internet.
- Cocok untuk penyimpanan konfigurasi dan riwayat.

### 3.2 Offline Architecture

Achlys Mode tidak membutuhkan:
- Cloud server.
- Backend hosting.
- Akun pengguna.
- Firebase atau Supabase.
- MySQL atau PostgreSQL.
- Koneksi internet untuk menjalankan fitur utama.

Database disimpan pada direktori lokal pengguna, misalnya:

`%LOCALAPPDATA%/AchlysMode/data/achlys.db`

---

## 4. Core Features

### 4.1 Game Launcher & Library

Fungsi untuk mengelola game yang akan dioptimalkan.

Fitur:
- Menambahkan game secara manual.
- Memilih executable `.exe`.
- Menyimpan lokasi instalasi game.
- Menghapus game dari library.
- Menjalankan game melalui Achlys Mode.
- Mendeteksi game yang sedang berjalan.
- Menghubungkan game dengan profil optimasi.

Game tidak harus berasal dari Steam atau launcher tertentu.

### 4.2 Adaptive Game Detection

Sistem mendeteksi game yang berjalan dan menentukan profil keamanan serta optimasi yang sesuai.

Informasi deteksi:
- Process name.
- Executable path.
- Publisher signature jika tersedia.
- Game identity.
- Status proses.
- Profil yang terhubung.

Nama file saja tidak cukup untuk menentukan identitas dan tingkat kepercayaan sebuah game.

### 4.3 Adaptive Safety Engine

Fitur inti untuk menentukan tindakan yang boleh dan tidak boleh dilakukan Achlys Mode.

Tingkat kebijakan:

**Competitive Profile**
- Monitoring read-only.
- Tidak memanipulasi proses game.
- Tidak melakukan DLL injection.
- Overlay nonaktif secara default sampai kompatibilitas teruji.
- Tidak mengubah sistem anti-cheat.

**Standard Profile**
- Mengizinkan optimasi Windows yang telah divalidasi.
- Pengelolaan aplikasi latar belakang secara selektif.
- Power plan jika didukung.
- Overlay jika kompatibel.

**Unknown Profile**
- Monitoring saja.
- Tidak menjalankan optimasi otomatis.
- Overlay dinonaktifkan.
- Meminta keputusan pengguna sebelum tindakan tambahan yang berisiko.

Invariant keamanan untuk semua profil:
- Tidak ada memory manipulation.
- Tidak ada DLL injection.
- Tidak ada driver injection.
- Tidak ada game process hooking.
- Tidak ada modifikasi anti-cheat.
- Tidak ada penghentian paksa layanan keamanan.

Kebijakan internal Achlys bukan sertifikasi atau jaminan kompatibilitas resmi dari developer game.

### 4.4 Gaming Mode

Gaming Mode adalah pusat pengelolaan optimasi ketika game sedang berjalan.

Fitur:
- Aktivasi manual.
- Aktivasi otomatis ketika game terdeteksi.
- Hybrid activation.
- Pemilihan profil optimasi.
- Pengaturan fitur secara individual.
- Automatic restoration setelah sesi game berakhir.

Gaming Mode harus memiliki status:
- Inactive.
- Preparing.
- Active.
- Suspended.
- Restoring.
- Error.

### 4.5 Focus & Notification Management

Fitur untuk mengurangi gangguan ketika bermain.

Fungsi:
- Integrasi dengan Windows Do Not Disturb / notification settings yang didukung.
- Mengaktifkan Focus secara otomatis.
- Mengembalikan pengaturan sebelumnya.
- Mengatur aplikasi yang boleh tetap memberikan notifikasi.
- Memisahkan pengaturan notifikasi Windows dan notifikasi internal aplikasi.

Discord harus tetap dapat digunakan untuk voice chat dan komunikasi.

Achlys tidak boleh mematikan layanan notifikasi Windows secara paksa atau mengubah konfigurasi Discord tanpa izin.

### 4.6 Background App Optimization

Fitur untuk mengidentifikasi aplikasi yang tidak prioritas dan membantu mengurangi penggunaan resource.

Kategori aplikasi:

| Kategori | Perilaku |
|---|---|
| Protected Apps | Tidak diubah |
| Essential System | Tidak diubah |
| Low Priority | Dapat direkomendasikan untuk ditutup |
| Background Apps | Dapat dievaluasi |
| Unknown Apps | Tidak diubah otomatis |

Tindakan optimasi:

**Level 1 — Detection**
- Mengidentifikasi aplikasi yang berjalan.
- Mengukur CPU dan penggunaan memori.
- Menampilkan aplikasi yang berpotensi tidak diperlukan.

**Level 2 — Recommendation**
- Merekomendasikan aplikasi untuk ditutup.
- Meminta persetujuan pengguna.

**Level 3 — Safe Optimization**
- Meminta aplikasi menutup secara normal.
- Menggunakan metode pengelolaan yang aman dan teruji.

**Level 4 — Force Termination**
- Tidak menjadi optimasi otomatis.
- Tidak dilakukan pada aplikasi protected maupun essential.
- Jika kelak tersedia, harus membutuhkan tindakan eksplisit pengguna dan peringatan risiko.

Achlys tidak boleh menganggap semua aplikasi yang menggunakan RAM sebagai aplikasi yang harus dihentikan.

### 4.7 Protected Apps / Whitelist

Fitur untuk melindungi aplikasi yang harus tetap berjalan selama gaming.

Contoh:
- Discord.
- OBS Studio.
- Steam.
- Riot Client.
- Aplikasi komunikasi lainnya.

Perilaku:
- Tidak dihentikan otomatis.
- Tidak dibatasi secara agresif.
- Tidak diubah prioritasnya tanpa izin.
- Tetap dapat berjalan selama Gaming Mode aktif.

Protected Apps dapat diatur pengguna melalui Settings.

### 4.8 Performance Monitoring

Menampilkan informasi performa sistem secara real-time.

Data monitoring:
- CPU Usage.
- RAM Usage.
- GPU Usage.
- VRAM Usage.
- CPU Temperature jika sensor tersedia.
- GPU Temperature jika sensor tersedia.
- FPS jika metode pengukuran kompatibel dan dapat diandalkan.

Persyaratan:
- Monitoring harus berjalan dengan overhead minimal.
- Data sementara disimpan di memori.
- Tidak menulis data setiap detik ke SQLite.
- Sensor yang tidak tersedia tidak boleh menyebabkan aplikasi crash.
- FPS tidak boleh ditampilkan sebagai angka estimasi yang seolah-olah akurat.

### 4.9 Performance Profiles

Tiga profil utama:

**Eco Mode**
- Memprioritaskan efisiensi daya.
- Tidak melakukan optimasi agresif.
- Cocok untuk penggunaan laptop dengan baterai.

**Balanced Mode**
- Keseimbangan konsumsi daya dan performa.
- Menjadi profil default.

**Performance Mode**
- Memprioritaskan responsivitas sistem.
- Dapat menggunakan power plan Windows yang sesuai.
- Mempertimbangkan temperatur dan konsumsi daya.

Tidak ada jaminan bahwa perubahan power plan akan meningkatkan FPS pada setiap perangkat.

### 4.10 Gaming Overlay

Overlay merupakan jendela eksternal terpisah, bukan bagian dari proses rendering game.

Fitur:
- Toggle ON/OFF.
- Pengaturan posisi.
- Pengaturan transparansi.
- Pengaturan informasi yang ditampilkan.
- Per-game overlay settings.
- External always-on-top window.

Informasi overlay:
- CPU Usage.
- RAM Usage.
- GPU Usage.
- VRAM Usage.
- Temperatur jika tersedia.
- FPS jika kompatibel.

Status overlay:
- Disabled.
- Enabled.
- BlockedBySafety.
- TemporarilySuspended.

Aturan:
- Default global OFF.
- Pengguna dapat mengaktifkannya.
- Per-game toggle tersedia.
- Adaptive Safety memiliki hak untuk menonaktifkan sementara overlay yang belum terverifikasi kompatibilitasnya.
- Tidak menggunakan DLL injection atau game hooking.

### 4.11 Game Session Manager

Fitur pengelolaan sesi gaming.

Informasi:
- Nama game.
- Waktu mulai.
- Durasi sesi.
- Waktu selesai.
- Profil yang digunakan.
- Ringkasan penggunaan resource.

Sistem harus mampu mendeteksi game yang ditutup dan memulai proses restoration.

### 4.12 Automatic Restore & Recovery

Setiap optimasi yang mengubah pengaturan Windows harus memiliki mekanisme pemulihan.

Alur:
1. Membaca kondisi awal.
2. Menyimpan snapshot.
3. Menjalankan perubahan.
4. Memverifikasi hasil.
5. Memulihkan kondisi sebelumnya setelah sesi selesai.

Recovery harus bersifat conditional.

Artinya, Achlys tidak boleh menimpa perubahan yang dilakukan pengguna secara manual setelah optimasi dijalankan.

Jika aplikasi crash:
- Snapshot harus tetap tersedia.
- Status perubahan dapat diperiksa ketika aplikasi dibuka kembali.
- Pemulihan hanya dilakukan untuk perubahan yang memang masih menjadi tanggung jawab Achlys.

---

## 5. User Interface & Navigation

### 5.1 Dashboard

Menampilkan:
- Status Gaming Mode.
- Game yang sedang berjalan.
- CPU Usage.
- RAM Usage.
- GPU Usage.
- Status Adaptive Safety.
- Status overlay.
- Tombol aktivasi Gaming Mode.

### 5.2 Game Library

Menampilkan:
- Daftar game.
- Ikon game jika tersedia.
- Lokasi executable.
- Profil yang digunakan.
- Tombol Play.
- Tombol Settings.

### 5.3 Game Mode

Menampilkan:
- Focus Mode.
- Background App Optimization.
- Performance Profile.
- Protected Apps.
- Auto Restore.
- Overlay Settings.

### 5.4 Performance Monitor

Menampilkan grafik:
- CPU.
- RAM.
- GPU.
- VRAM.
- Temperature.
- FPS jika tersedia.

### 5.5 Overlay Settings

Menampilkan:
- Global toggle.
- Per-game toggle.
- Transparansi.
- Posisi overlay.
- Informasi yang ingin ditampilkan.

### 5.6 Settings

Menampilkan:
- Startup behavior.
- Default Gaming Profile.
- Adaptive Safety.
- Database information.
- Application version.
- Logging settings.
- Reset configuration.

---

## 6. Database Design

Database menggunakan SQLite.

### 6.1 Proposed Tables

| Table | Fungsi |
|---|---|
| games | Data game |
| game_profiles | Profil optimasi per game |
| app_settings | Pengaturan global |
| overlay_settings | Pengaturan overlay |
| safety_policies | Kebijakan keamanan |
| protected_apps | Daftar aplikasi terlindungi |
| optimization_rules | Aturan optimasi |
| session_logs | Riwayat sesi gaming |
| system_snapshots | Snapshot pengaturan sebelum optimasi |
| audit_logs | Riwayat tindakan Achlys |

### 6.2 Database Rules

- Database bersifat lokal.
- Tidak ada sinkronisasi cloud.
- Tidak menyimpan data pribadi yang tidak dibutuhkan.
- Tidak menyimpan screenshot game.
- Tidak menyimpan data monitoring setiap detik.
- Backup database sebelum migrasi skema.
- Menangani database corruption secara aman.

---

## 7. System Architecture

### 7.1 High-Level Architecture

Frontend:
- React.
- TypeScript.
- Dashboard.
- Game Library.
- Settings.
- Overlay UI.

Backend:
- Rust.
- Game Detection Engine.
- Adaptive Safety Engine.
- Performance Monitoring Engine.
- Optimization Execution Engine.
- Background App Manager.
- Recovery Manager.
- Database Manager.

System Integration:
- Windows API.
- Process Management.
- Power Management.
- Notification Settings.
- Hardware Monitoring.

### 7.2 Execution Flow

Game Detection Engine  
→ Adaptive Safety Engine  
→ Policy Validation  
→ Optimization Execution Engine  
→ System Verification  
→ Audit Logging  
→ Recovery Manager

Frontend tidak boleh menentukan sendiri tindakan keamanan. Setiap operasi harus divalidasi kembali oleh Rust backend.

### 7.3 Security Requirements

- Least privilege.
- Minimal Tauri capabilities.
- Tidak memberikan akses arbitrary shell execution kepada frontend.
- Validasi setiap command di backend.
- Tidak meminta administrator privilege secara default.
- Tidak mengakses memory game.
- Tidak melakukan process injection.
- Tidak memodifikasi anti-cheat.
- Semua perubahan sistem harus tercatat.

---

## 8. Non-Functional Requirements

### Performance
- Penggunaan resource aplikasi harus minimal.
- Tidak ada proses polling yang tidak diperlukan.
- Monitoring memiliki interval yang dapat dikonfigurasi.
- UI tidak boleh membebani thread utama.

### Reliability
- Tidak crash ketika sensor tidak tersedia.
- Tidak crash ketika game ditutup secara tiba-tiba.
- Pemulihan konfigurasi harus dapat dilakukan setelah restart.
- Kegagalan satu modul tidak boleh merusak keseluruhan aplikasi.

### Compatibility
- Windows 11 sebagai target utama.
- Windows 10 best effort.
- Kompatibilitas per-game harus diuji.
- Tidak menjamin semua game dan anti-cheat kompatibel dengan overlay.

### Privacy
- Local-only.
- No telemetry by default.
- No account system.
- No cloud dependency.

---

## 9. MVP Scope

Fokus MVP adalah membangun fondasi yang stabil sebelum menambahkan optimasi lanjutan.

### P0 — Core MVP

- [ ] Desktop application menggunakan Tauri 2.
- [ ] Game Library.
- [ ] Manual Game Detection.
- [ ] Automatic Game Detection.
- [ ] Gaming Mode ON/OFF.
- [ ] Adaptive Safety Engine.
- [ ] Focus / Do Not Disturb integration.
- [ ] Protected Apps.
- [ ] Basic Background App Detection.
- [ ] CPU dan RAM monitoring.
- [ ] Game Profiles.
- [ ] SQLite integration.
- [ ] Automatic Restore.
- [ ] Audit Logging.

### P1 — Advanced Optimization

- [ ] GPU dan VRAM monitoring.
- [ ] Temperature monitoring.
- [ ] Performance Profiles.
- [ ] Background App Optimization.
- [ ] Power Plan Management.
- [ ] External Gaming Overlay.
- [ ] Per-game overlay configuration.
- [ ] Session History.

### P2 — Enhancement

- [ ] FPS Monitoring.
- [ ] Advanced Performance Report.
- [ ] Benchmark Comparison.
- [ ] Advanced Custom Rules.
- [ ] Additional Hardware Monitoring.

---

## 10. Testing & Validation

### 10.1 Compatibility Testing

Game yang menjadi kandidat pengujian:
- Valorant + Riot Vanguard.
- Roblox.
- Game Steam non-competitive.
- Game tanpa anti-cheat.
- Game dengan anti-cheat pihak ketiga.

Pengujian Valorant harus menggunakan pendekatan konservatif. Tidak boleh mengubah atau memanipulasi Vanguard.

### 10.2 Functional Testing

- Game Detection.
- Profile Switching.
- Focus Mode.
- Protected Apps.
- Background App Detection.
- Overlay Toggle.
- Automatic Restore.
- Crash Recovery.
- Database Recovery.

### 10.3 Performance Benchmark

Pengujian dilakukan dengan kondisi yang sama sebelum dan sesudah optimasi.

Metrik:
- Average FPS.
- 1% Low FPS.
- Frame Time.
- CPU Usage.
- RAM Usage.
- GPU Usage.
- Temperature.
- Achlys Mode resource consumption.

Tidak boleh mengklaim peningkatan FPS tanpa hasil benchmark yang dapat direproduksi.

### 10.4 Low-End Device Testing

Target pengujian:
- Laptop RAM 4 GB.
- Laptop RAM 8 GB.
- Integrated GPU.
- CPU kelas entry-level.
- Penyimpanan SSD dan HDD jika tersedia.

---

## 11. Development Roadmap

### Phase 1 — Foundation
- Setup Rust dan Tauri 2.
- Setup React dan TypeScript.
- Implementasi SQLite.
- Pembuatan UI dasar.
- System monitoring dasar.

### Phase 2 — Game Management
- Game Library.
- Game Detection.
- Game Profiles.
- Gaming Mode State Manager.

### Phase 3 — Safety & Optimization
- Adaptive Safety Engine.
- Protected Apps.
- Focus Mode.
- Background App Detection.
- Safe Optimization.
- Automatic Restore.

### Phase 4 — Overlay & Advanced Features
- External Overlay.
- GPU Monitoring.
- Temperature Monitoring.
- Session History.
- Performance Reports.

### Phase 5 — Testing & Release
- Compatibility Testing.
- Security Testing.
- Performance Benchmark.
- Installer Packaging.
- Release Candidate.

---

## 12. Product Constraints & Risks

| Risiko | Mitigasi |
|---|---|
| Anti-cheat menganggap overlay sebagai aplikasi tidak kompatibel | Overlay OFF secara default dan pengujian kompatibilitas |
| Optimasi menutup aplikasi penting | Protected Apps dan user approval |
| Windows mengubah pengaturan secara eksternal | Conditional rollback |
| Sensor hardware tidak tersedia | Graceful fallback |
| Background optimization menimbulkan gangguan | Safe action dan validasi |
| SQLite corruption | Backup dan recovery |
| Perbedaan versi Windows | Compatibility layer dan feature detection |

---

## 13. Final Product Decisions

Keputusan yang telah ditetapkan:

| Aspek | Keputusan |
|---|---|
| Product Name | Achlys Mode |
| Platform | Windows Desktop |
| Framework | Tauri 2 |
| Backend | Rust |
| Frontend | React + TypeScript |
| Database | SQLite |
| Internet Dependency | Tidak ada |
| Architecture | Offline-first |
| Gaming Mode | Adaptive |
| Safety Strategy | Adaptive Safety |
| Overlay | External, optional |
| Overlay Default | OFF |
| Overlay Control | Global dan per-game |
| Discord | Protected App |
| Background Apps | Selective Optimization |
| Restoration | Automatic, conditional |
| Kernel Driver | Tidak digunakan |
| DLL Injection | Dilarang |
| Game Memory Manipulation | Dilarang |

---

## 14. Product Definition

Achlys Mode bukan RAM Cleaner, bukan overclocking utility, dan bukan aplikasi yang mematikan layanan Windows secara agresif.

Achlys Mode adalah **Windows Gaming Optimization & Background Resource Management Utility** yang membantu pengguna mendapatkan lingkungan gaming yang lebih fokus, efisien, dan terkontrol.

Prioritas utama produk:

1. Stabilitas sistem.
2. Keamanan dan kompatibilitas game.
3. Pengelolaan aplikasi latar belakang.
4. Pengurangan gangguan.
5. Monitoring performa.
6. Optimasi performa yang terukur.

**End of PRD — Achlys Mode v1.0.0**
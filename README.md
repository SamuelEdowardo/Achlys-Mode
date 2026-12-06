# Achlys Mode

Aplikasi desktop Windows (Tauri 2, Rust, React, TypeScript, Tailwind CSS, SQLite) untuk pengelolaan sumber daya sistem, pengurangan gangguan notifikasi, pemantauan performa ringan, dan optimasi sesi gaming yang aman, offline-first, dan dapat dikembalikan.

## Peta Dokumentasi Proyek

| Dokumen | Fungsi |
|---|---|
| [PRD.md](PRD.md) | Spesifikasi produk lengkap (tujuan, fitur inti, non-fungsional, keputusan final). |
| [AGENTS.md](AGENTS.md) | Aturan kerja wajib untuk coding agent dan kontributor (keamanan Rust/Tauri, kebersihan kode, dan filter `antislop`). |
| [DESIGN.md](DESIGN.md) | Arah visual resmi (`Precision Instrument`, dial `ENERGY 1 / RHYTHM 2 / MOTION 1`), token warna terverifikasi WCAG AA, tipografi, dan alasan desain. |
| [docs/UI_SPEC.md](docs/UI_SPEC.md) | Spesifikasi antarmuka hasil filter `antislop-ui` untuk navigation shell, 6 layar utama, external overlay, state `Empty/Loading/Error`, dan aksesibilitas. |
| [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) | Arsitektur Tauri 2, 7 engine backend Rust, pipeline eksekusi, dan batas keamanan IPC. |
| [docs/SAFETY_AND_RECOVERY.md](docs/SAFETY_AND_RECOVERY.md) | Aturan mutlak anti-injection/anti-cheat, Adaptive Safety Engine, state machine Gaming Mode, background app policy, dan conditional recovery. |
| [docs/DATABASE.md](docs/DATABASE.md) | Desain 10 tabel SQLite lokal (`%LOCALAPPDATA%/AchlysMode/data/achlys.db`), strategi backup migrasi, dan aturan penyimpanan monitoring. |
| [docs/TESTING_AND_ROADMAP.md](docs/TESTING_AND_ROADMAP.md) | Cakupan MVP (`P0/P1/P2`), target uji kompatibilitas (Valorant + Riot Vanguard, Roblox), benchmark jujur, matriks risiko, dan 5 fase roadmap. |
| [writing-block.md](writing-block.md) | Dokumen spesifikasi sumber awal (disimpan utuh sebagai arsip referensi). |

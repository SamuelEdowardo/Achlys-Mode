# Achlys Mode

Aplikasi desktop Windows (Tauri 2, Rust, React, TypeScript, Tailwind CSS, SQLite) untuk pengelolaan sumber daya sistem, pengurangan gangguan notifikasi, pemantauan performa ringan, dan optimasi sesi gaming yang aman, offline-first, dan dapat dikembalikan.

**Versi:** `1.0.0-rc.1` (Release Candidate)

## Arsitektur & Batasan Keamanan

- **Offline-First & Local-Only:** Seluruh data tersimpan di `%LOCALAPPDATA%\AchlysMode\data\achlys.db` tanpa server cloud, tanpa akun, dan tanpa telemetri keluar.
- **Anti-Injection & Anti-Cheat Safe:** Tidak melakukan memory manipulation, DLL injection, kernel driver loading, atau modifikasi layanan anti-cheat (seperti Riot Vanguard). External Gaming Overlay berjalan sebagai jendela Tauri terpisah.
- **Least Privilege:** Konfigurasi `src-tauri/capabilities/` melarang eksekusi shell sewenang-wenang dari frontend, dan installer NSIS dikonfigurasi ke mode `currentUser`.
- **Ikon Aplikasi:** Ikon di `src-tauri/icons/` saat ini merupakan monogram geometris placeholder hingga aset ikon final disediakan.

## Prasyarat Build Windows

- Node.js 24+ dan npm 11+
- Rust toolchain (`x86_64-pc-windows-msvc`)
- Visual Studio Build Tools 2022 dengan beban kerja **Desktop development with C++** dan Windows 10/11 SDK
- Microsoft Edge WebView2 Runtime (bawaan Windows 11)

## Perintah Pengembangan & Verifikasi

```powershell
npm install
npm run verify:release
cargo test --manifest-path "src-tauri/Cargo.toml"
npx tauri dev
npx tauri build
```

## Dokumen Spesifikasi Produk

- [PRD.md](PRD.md): Spesifikasi produk dan persyaratan non-fungsional Achlys Mode.
- [writing-block.md](writing-block.md): Dokumen arsip spesifikasi sumber awal.

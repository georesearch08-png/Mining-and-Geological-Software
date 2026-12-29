---
name: "effective-and-efficient"
description: "Optimalkan efisiensi iterasi, komputasi, dan manajemen token AI untuk pengembangan software, skrip, dan pemrosesan data geologi. Gunakan saat memulai sesi development atau ketika mengelola tugas komputasi berat."
---

# AI Workflow & Memory Optimizer

Panduan operasional ini dirancang untuk memastikan setiap interaksi dengan AI berjalan efisien, hemat token, dan langsung berfokus pada hasil eksekusi lokal.

## 1. Prinsip Efisiensi Token & Memori
- **Incremental Iteration (Iterasi Bertahap):** Jangan pernah meminta seluruh kode ditulis ulang dari awal untuk perubahan kecil. Gunakan perintah spesifik seperti *"Perbarui fungsi X di baris Y"* atau *"Tambahkan modul Z ke file existing"*.
- **Offload Heavy Computation (Alihkan Komputasi Berat):** Biarkan komputer lokal Anda yang mengeksekusi skrip Python/FastAPI/Electron. AI bertugas sebagai arsitek peninjau atau pembuat logika, bukan sebagai mesin *runtime*.
- **Modular Prompting:** Pecah tugas besar (seperti membangun aplikasi 3D/Database) menjadi modul terisolasi (misal: fokus ke parsing data dulu, baru ke UI, lalu ke AI lokal).

## 2. Alur Kerja Standar (Standard Operating Procedure)
1. **Definisikan Konteks Global:** Sampaikan batasan teknis di awal (misal: *Target: Python 3.12, Qt6/Electron, 100% offline*).
2. **Gunakan Snippet Ringkas:** Minta draf atau blok kode kecil alih-alih seluruh dokumen jika tidak diperlukan.
3. **Validasi Lokal:** Uji kode di terminal lokal Anda (`python -m uvicorn`, `npm start`, dll.) sebelum meminta AI melakukan *debugging* lanjutan berdasarkan pesan *error* spesifik.
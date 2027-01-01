# Ringkasan Perubahan Port ke Rust

Commit: `8c7dbf0f`
Author: `korrb <koruci.gt@gmail.com>`
Pesan commit: `Port pure-logic C++ modules to Rust workspace`

Semua modul C++ murni (pure logic / tanpa ketergantungan Skia, NDK, JNI, GPU, atau library C eksternal) telah di-port ke Rust tanpa dependency eksternal (`shared/rust/`) sambil mempertahankan seluruh desain, tampilan, UI, dan file C++/Kotlin asli.

## Daftar File yang Ditambahkan

1. `shared/rust/.gitignore` — mengabaikan folder build `target/`.
2. `shared/rust/Cargo.toml` & `shared/rust/Cargo.lock` — Cargo workspace (`edition = "2024"`, `resolver = "3"`) yang menyatukan `am_easing` dan 6 crate baru.
3. `shared/rust/am_frames/` — port dari `shared/cpp/frames.h`:
   - `latest_ms`, `held_ms`, `middle_ms`
4. `shared/rust/am_particles/` — port dari `shared/cpp/particles.cpp`:
   - simulasi partikel deterministik, penjadwalan beat, drag, swirl, depth perspective, rotasi warna, frame confetti
5. `shared/rust/am_warp/` — port dari `shared/cpp/warp.cpp`:
   - `along`, `anchor`, `top_start`, `at_rest`, Thin-Plate Spline (`solve`, `source`), `mesh_angles`, `mesh_source`
6. `shared/rust/am_textanim/` — port dari `shared/cpp/textanim.cpp`:
   - pemisahan UTF-8 / grapheme (`split`), `ranks`, `shuffled_ranks`, `reveal`, `range_weight`, `count_numbers`, `frame_ms`, `format_timecode`, `scramble`, `space_rows`, `type_times`, `blip_times`, `picked`, `shake`
7. `shared/rust/am_cutout/` — port dari `shared/cpp/cutout.cpp`:
   - `letterbox`, `unpremultiply`, `net_input`, `clean`, `refine`
8. `shared/rust/am_audio_dsp/` — port dari `shared/cpp/audio_dsp.cpp`:
   - primitif `detail` (`Ramp`, `Biquad`, `StereoBuffer`, `Comb`, `Allpass`) + `Equalizer`, `Filters`, `Reverb`, `Delay`, `Compressor`, `NoiseGate`, `PitchShifter`, `Vibrato`, `RingModulator`, `Distortion`, `Rotate8D`, `Harmony`, `Limiter`, `Chain`

## Verifikasi

- Output Rust dicocokkan langsung dengan hasil kompilasi C++20 (`g++ -std=c++20 -O2`).
- `cargo test --workspace` di `shared/rust` lulus semua: 8 test passed, 0 warning, 0 error.
- Di `am_audio_dsp`, `Limiter` memakai `f32::next_down()` (stabil) sebagai pengganti `std::nextafter(float, 0.0f)`.

## Cara Pakai Zip

- Opsi 1 (langsung push commit lokal yang sudah ada): `git push origin main`
- Opsi 2 (apply patch di clone lain): `git am commit.patch`
- Opsi 3 (ekstrak langsung ke root repo): unzip isi folder `shared/rust/...` lalu `git add shared/rust && git commit`.

<p align="center">
  <img src="docs/logo.png" alt="AbsentMotion In Rust" width="128" height="128">
</p>

# AbsentMotion In Rust

A free, open-source motion graphics, animation and video editor for Android, with its engine being moved from C++ to Rust,
one module at a time.

This is an **unofficial fork** of [AbsentMotion](https://github.com/Comett1225/AbsentMotion) by the AbsentMotion authors.
The app and its features are their work. This fork is not affiliated with or endorsed by them.

<p align="center">
  <img src="fastlane/metadata/android/en-US/images/phoneScreenshots/1.png" alt="The editor with a photo and a title on the timeline" width="280">
  &nbsp;&nbsp;
  <img src="fastlane/metadata/android/en-US/images/phoneScreenshots/2.png" alt="Effect parameters on a layer" width="280">
</p>

## Rust port status

The goal is to keep the look and behaviour the same. The user interface stays in Kotlin; only engine code is ported.

| Module (`shared/rust`) | What it does | Used by the app |
|---|---|---|
| `am_easing` | Keyframe easing and noise | Yes |
| `am_warp` | Warp effect geometry | Yes |
| `am_textanim` | Text animation | Yes |
| `am_audio_dsp` | Audio effects | Not yet, C++ is used |
| `am_cutout` | Background removal pixel work | Not yet, C++ is used |
| `am_particles` | Particle effect | Not yet, C++ is used |
| `am_frames` | Frame timing | Not yet, C++ is used |

`am_ffi` links the modules in use into one static library for the C++ engine. Most of the engine is still C++, and
Skia, ncnn, whisper.cpp and other third-party libraries stay as they are.

No speed or memory improvement has been measured. This is a port in progress, not a faster build.

## Features

- Layers or tracks timeline, keyframes with easing curves
- More than 260 effects, transitions and animations
- Shapes, freehand drawing, text with many fonts
- 3D camera, lights and 3D models
- Motion tracking, background removal, AI slow motion, auto captions
- Audio effects, beat markers, voice and music splitting
- Export to MP4, MOV, MKV, WebM, GIF, image sequences and audio
- Opens Alight Motion XML and `.amproj`, Adobe Animate `.fla`, PSD, Lottie
- Works offline, no account, no ads; 31 languages including Indonesian

## Requirements

Android 13 or newer on a 64-bit ARM phone or tablet. The original project also has a Compatible build for Android 8 to 12;
it has not been tested with the Rust modules.

## Get a test APK

This fork has no releases yet.

1. Open **Actions**, then **rust-apk**, then **Run workflow**.
2. When it finishes, download the `rust-apk` artifact and unzip it.
3. Install the APK. It is a debug build that installs next to the original app, as **AbsentMotion In Rust Test**.

## Build it yourself

See [`docs/BUILD.md`](docs/BUILD.md). On top of that you need Rust with the Android target:

```
rustup target add aarch64-linux-android
```

To test the Rust modules alone:

```
cd shared/rust
cargo test
```

## Credits and licence

Based on AbsentMotion by the AbsentMotion authors, https://github.com/Comett1225/AbsentMotion

Released under the [Apache License 2.0](LICENSE). Files in this fork have been modified from the original. Keep
[`NOTICE`](NOTICE) and show its credit if you redistribute it. Third-party software is listed in
[`THIRD_PARTY_NOTICES.md`](THIRD_PARTY_NOTICES.md).

# SmartNotes

A fast handwritten notes app for Android tablets.

![Browsing notes, then writing, drawing, moving and typing on a new page](docs/media/demo.gif)

## What it does

| | |
|---|---|
| Write | Ball pen, fountain pen, brush and pencil, in five widths and 18 colours |
| Highlight | Freehand or ruler-straight |
| Erase | Whole strokes, or just the part you rub |
| Draw shapes | Draw one roughly and it comes out tidy, or pick one and drag |
| Select | Circle anything to move, resize, recolour, copy or paste it |
| Type | Text boxes in four sizes, plain or bold |
| Add | Pictures, PDFs to write on, and sound recordings |
| Pages | Dots, lines, grid or blank, on five papers. Add, copy, reorder, delete |
| Organize | Folders, favorites, search, and a trash that gives notes back |
| Share | Save a note as a PDF that stays sharp at any size |

Notes save themselves on the tablet. Nothing is sent anywhere.

The tools slide away while you write and come back when you stop. Box your
questions and tap a number to work on one at a time.

## Not yet

- **Checking math.** You can box a question, but its marks in the sample note
  are a scripted demo. The app can't read handwriting, so your own lines stay
  grey. [The plan](docs/backend.md).
- **Searching handwriting.** Search finds note names and typed words.
- Locking a note, and syncing between devices.

## Gestures

| | |
|---|---|
| Move around | One finger to scroll, two to zoom |
| Undo, redo | Two-finger tap, three-finger tap |
| Erase quickly | Hold the pen's button |
| Straighten a line | Hold the pen still at the end of it |
| A note's menu | Hold the note |
| Paste | Hold a finger on the page |
| A tool's settings | Tap the tool again |

## Build it

You need Rust, Java, and the Android SDK with an NDK. The app runs on
Android 11 and up.

```sh
rustup target add aarch64-linux-android
./android/build.sh        # makes android/build/SmartNotes.apk
```

On a computer:

```sh
cargo run --release --bin desktop
```

## How it's made

Rust, drawn on the GPU with [wgpu](https://wgpu.rs). One shader draws every
box, letter and pen stroke. Nothing redraws unless something changes.

| | |
|---|---|
| `core/` | The whole app. Needs no window, so tests drive it directly. |
| `android/` | A little Java for the screen, pen, keyboard and files |
| `desktop/` | A desktop window, for working on the app |

```sh
cargo test                        # behaviour
cargo run --release -- out/       # pictures of each screen, no window
cargo run --release --example load  # speed on a very full page
```

MIT licensed. The [Geist](https://vercel.com/font) typeface is under the
[Open Font License](assets/fonts/OFL.txt).

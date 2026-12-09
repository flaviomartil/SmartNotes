# SmartNotes

Handwritten math notes that show you which line went wrong.

![Opening a note, fixing a wrong line, and solving the question](docs/media/demo.gif)

Each question sits in a box. The box's left edge fills in as you work: green
for a line that follows, a red notch for one that doesn't. Tap the notch for a
hint. When every line is right, the box closes.

## Where it is

The interface works. The checking in the picture is a scripted demo: the app
can't read or check your handwriting yet, so your own lines stay grey. Notes
aren't saved yet either. [What's next for that](docs/backend.md).

## Use it

| | |
|---|---|
| Write | Pen |
| Erase a stroke | Hold the pen's button, or pick the eraser |
| Move around | One finger to scroll, two to zoom |
| Undo, redo | Two-finger tap, three-finger tap |
| Make a question | Pick the box tool and drag |
| See one question | Tap its number |
| Pen colour and width | Tap the pen again |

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
| `android/` | About 150 lines of Java that pass the pen and screen to Rust |
| `desktop/` | The same, for a desktop window |

```sh
cargo test                        # behaviour
cargo run --release -- out/       # pictures of each screen, no window
cargo run --release --example load  # speed on a very full page
```

MIT licensed. The [Geist](https://vercel.com/font) typeface is under the
[Open Font License](assets/fonts/OFL.txt).

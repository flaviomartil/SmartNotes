# Backend plan

Not built yet. In this order:

1. **Saving.** One file per note. Every stroke, erase and undo is added to the
   end, so a crash loses at most the stroke being written, and opening a note
   replays the file.
2. **Reading.** Our own handwriting model runs on the tablet, one line at a
   time, when the pen pauses. Nothing leaves the device.
3. **Checking.** Compare each line with the one above using exact fractions,
   never decimals. Start with linear and polynomial equations in one variable,
   then inequalities and rational expressions. A wrong line comes with a value
   of *x* that proves it.
4. **Hints.** Try small repairs to a wrong line, such as flipping a sign. If
   one makes it right, that's where the hint points.

Saving and checking will be Rust, inside `core`. If the app can't read or prove
a line, the line stays grey. It never guesses.

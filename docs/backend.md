# Backend plan

Saving is built: one file per note in the app's private folder, written a
moment after you stop. The rest isn't yet. In this order:

1. **Reading.** Our own handwriting model runs on the tablet, one line at a
   time, when the pen pauses. Nothing leaves the device.
2. **Checking.** Compare each line with the one above using exact fractions,
   never decimals. Start with linear and polynomial equations in one variable,
   then inequalities and rational expressions. A wrong line comes with a value
   of *x* that proves it.
3. **Hints.** Try small repairs to a wrong line, such as flipping a sign. If
   one makes it right, that's where the hint points.

The rules for what may be marked, and who decides, are in
[checking.md](checking.md).

It will be Rust, inside `core`. If the app can't read or prove
a line, the line stays grey. It never guesses.

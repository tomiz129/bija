# Reading and fixing Bija

**English** · [日本語](usability.ja.md)

## Baseline and decision

At `f492003` the 40 example files had 21 move markers on 826 code lines, including five in declarations. The bootstrap had 25 on 2,427 lines. Exclude blank and comment-only lines and hashes in quoted text. Run `python3 tools/marker_counts.py` for a repeatable estimate on the current tree. Frequency measures visual cost only. Keep explicit transfers because a later edit must not silently change which call takes the value.

## Pilot protocol

Use six to ten volunteers. Rotate the language order and alternate equivalent examples so the same answer cannot be memorized. Compare plain diffs and the editor separately. Use Python for shared control flow and Rust for transfers. Record familiarity with each language. A language without move checks cannot be scored on a move diagnostic.

1. In `examples/borrow.bija`, insert `game.away.points += 1` before the final call on `current`. Ask which scores change, what is printed (15), and whether changing `away` to `home` compiles (no).
2. In the tour’s ownership example remove the argument’s `#`. Ask which value becomes unavailable and how to fix the call. Compare the named argument with an inline temporary.
3. In a diff of the nested `when` and `match` case in `tests/review.rs`, identify the closing lines. Compare bare periods, comments and editor labels. Include a long function from `bootstrap/compiler.bija`.
4. Ask for a conditional set insertion with the flag false. Record whether the solution skips mutation. Repeat with mandatory insertion. Ask the reader to correct the duplicate binding in lesson 02 and the missing empty-list type in lesson 15.

Record correctness before feedback, time to the first correct answer, edits and the first diagnostic that helped. For an AI pilot use five equivalent variants per task, 20 fresh sessions per condition. Fix model, settings, reference length, time and retry budget. Compare the first passing run, expected behavior and repairs with or without hints. Never send private project data to run this test.

If two readers independently invert an effect, review that example and diagnostic before adding syntax. If hints help only in the editor, keep a source-level alternative for diffs. These are investigation triggers. Human and AI trials have not been run. Small samples cannot establish superiority.

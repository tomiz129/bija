# Keywords and symbols

**English** · [日本語](予約語と記号.md)

Use this design index with the [language specification](specification.md). Library names and concepts under discussion do not automatically reserve identifiers.

| Form | Meaning |
|---|---|
| `condition ? a : b` | Select one of two values of the same type. Only the selected expression runs. |
| `fn`, `return` | Define a function and return a result |
| `named` after a function name or its type parameters | Require argument names at the call site. Elsewhere it can be an identifier. |
| `const` | Retired and still reserved. Migrate declarations to `let`. |
| `let`, `var` | Immutable and mutable bindings. Both require a fresh name |
| `struct`, `enum`, `alias` | Record, variants, alternative type name |
| `pub`, `import` | Visibility and modules |
| `if`, `when`, `match`, `default` | Guard, ordered branches, patterns and fallback arms |
| `for`, `in`, `break`, `continue` | Loop, source, exit and next iteration |
| `true`, `false`, `and`, `or`, `not` | Boolean literals and logic |
| `try`, `defer` | Propagate failure and schedule cleanup |
| `as`, `from` | Conversion and borrow origin |
| `unsafe` | Restricted System operations |
| `:`, `.` | Open a block or introduce an arm, close a block on a separate line |
| `x.y`, `x.y()` | Field and method |
| `()`, `,` | Calls, grouping, Unit, tuples and list separators |
| `{}`, `[]` | Type parameters, collection literals and indexing |
| `&`, `!`, `#` | Read view, permission to modify, ownership transfer |
| `=`, `==`, `!=` | Assignment or named argument, equality, inequality |
| `<`, `<=`, `>`, `>=` | Ordered comparisons |
| `+`, `-`, `*`, `/`, `%`, `**` | Sum, difference, product, division, remainder, power |
| `..` | Inclusive literal range with inferred direction |
| `\|>` | Pass the preceding result as the first input |
| `"…"`, `${…}` | String and interpolation |
| `//`, `/* */`, `///` | Line, nested block and documentation comments |

Put the marker after the complete type in a declaration and after the value at a use site. In `Slice{Int}&` the marker applies to the whole slice. In `users!.append(user#)`, the caller permits changes to `users` and transfers ownership of `user`. Ordinary reads need no marker. The question mark remains unassigned. Bitwise AND uses `a & b`, inequality uses `a != b` and negation uses `not`.

A condition in `if`, a `when` arm, a conditional `for` or a ternary expression may use a mutable borrow. Combining it with `and` or `or` anywhere in the same condition is a compile-time error (`E_CONDITION`).

Use parentheses to disambiguate mixed logic and negative bases. A backtick delimits raw text. A dollar sign begins interpolation only in the braced form. Consult the [original symbol inventory](予約語と記号.md) for unassigned punctuation and tentative uses.

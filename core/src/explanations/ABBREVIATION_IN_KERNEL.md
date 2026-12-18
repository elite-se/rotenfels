An abbreviation where only the kernel is allowed.

Kernel terms come in two levels. The **kernel** has `0`, `1`, exits `k`,
`!s`, `s ? p, q`, `s ⊃ p`, `p; q`, `p | q`, `p*`, `{p}`, `↑p` and `p \ s`.
The **compact kernel** adds the abbreviations of the lecture's slide 359:

| Abbreviation | Statement | Definition |
|---|---|---|
| `s ·⊃ p` | `suspend p when immediate s` | `{(s ? 1, 2)*}; s ⊃ p` |
| `s ·⇒ p` | `await immediate s do p end` | `{(s ? (↑p; 2), 1)*}` |
| `s ⇒ p` | `await s do p end` | `1; s ·⇒ p` |
| `s ·> p` | `weak abort p when immediate s` | `{(↑p; 2) \| s ·⇒ 2}` |
| `s > p` | `weak abort p when s` | `{(↑p; 2) \| s ⇒ 2}` |
| `s ·≫ p` | `abort p when immediate s` | `s ·> (s ·⊃ p)` |
| `s ≫ p` | `abort p when s` | `s > (s ⊃ p)` |

When the kernel is asked for, write the expansion instead; the fix does that.
`rotenfels kernel --steps` shows how an abbreviation unfolds, one definition
at a time.

In ASCII, `≫` is `>>`, `⇒` is `=>`, `⊃` is `:>` and the dot is `.`.

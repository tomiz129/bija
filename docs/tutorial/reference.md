# Review and diagnostic index

**English** · [日本語](reference.ja.md)

[Tutorial](README.md) · [Language specification](../specification.md)

## Diagnose a failure

| Code | First check |
|---|---|
| [E_END](01.md) | Check for a missing or extra closing period. |
| [E_INDENT](06.md) | Check the shared indentation of multiline strings. |
| [E_NAME / E_TYPE](02.md) | Find the declaration and inspect its type with :vars. |
| [E_INIT / E_ASSIGN](03.md) | Initialize exactly once on every path that reaches the use. |
| [E_LOGIC](03.md) | Group mixed logical operators with parentheses. |
| [E_MIXED / E_ARITY](05.md) | Check the argument count and use one calling convention. |
| [E_INDEX / R_INDEX](07.md) | Check bounds or use get when an element may be missing. |
| [R_KEY](08.md) | Check key presence and distinguish insertion from update. |
| [E_MOVE / E_MOVED](10.md) | Trace the last owner and the point where ownership changed. |
| [E_BORROW](11.md) | Find the last read and check for overlapping mutable access. |
| [E_FROM / E_LIFETIME](11.md) | A returned borrow must have a live source allowed by its contract. |
| [E_PATTERN / E_EXHAUSTIVE](12.md) | Check missing or overlapping cases, including endpoints. |
| [E_OVERFLOW / R_OVERFLOW](13.md) | Widen operands before arithmetic or use checked_add. |
| [E_CONSTRAINT](14.md) | Verify that the type supports every required operation. |
| [E_IMPORT](15.md) | Look for a sibling file matching the module name. |
| [R_STACK](19.md) | Check the base case and whether every recursive call approaches it. |
| [E_SYSTEM / E_UNSAFE / R_MMIO](20.md) | Check the profile, operation, device address and access direction. |

## By topic

- [Hello, World!](01.md)
- [Print a receipt](02.md)
- [Choose the shipping fee](03.md)
- [Repeat a calculation](04.md)
- [Project — Quote a price including shipping](05.md)
- [Count characters in Unicode text](06.md)
- [Store line items in arrays and lists](07.md)
- [Look up keys and compare sets](08.md)
- [Give data its own operations](09.md)
- [Read, modify or take ownership](10.md)
- [How long does a borrow last?](11.md)
- [Model delivery and failure](12.md)
- [Plan for overflow](13.md)
- [Reuse code across types](14.md)
- [Split a program into modules](15.md)
- [Read arguments and standard input](16.md)
- [Project — Total a CSV file](17.md)
- [Clean up on exit](18.md)
- [Traverse recursive data](19.md)
- [Project — Send one character over UART](20.md)
- [Final project — Daily sales report](21.md)

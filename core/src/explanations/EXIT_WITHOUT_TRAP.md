An exit code that leaves more traps than surround it.

In the calculus, traps have no names. An exit is a number `k ≥ 2` that says
how many traps it leaves: `2` leaves the innermost trap, `3` leaves the
innermost and the one around it, and so on. `k` leaves `k − 1` traps.

```
{{0 | 3} | 1}    % `3` leaves both traps
{3}              % error: `3` leaves two traps, but only one surrounds it
```

`↑p` adds one to every exit code inside `p`, so that `p` can be put under one
more trap without changing where its exits go. Inside `↑`, an exit therefore
needs one more trap around the `↑`:

```
{↑2}             % error: inside `↑`, `2` counts as `3`
{{↑2}}           % fine
```

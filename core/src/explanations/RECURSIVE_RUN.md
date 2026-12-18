A module that runs itself, directly or through other modules.

`run M` is replaced by the body of `M` at compile time. A module that runs
itself would be replaced forever, so Esterel forbids it:

```esterel
module A:
run B
end module

module B:
run A          % error: A runs B, which runs A
end module
```

Repeat behaviour over time with `loop`, `every` or `repeat` instead.

Two modules with the same name.

`run M` names the module to instantiate, so every module needs its own name,
across all the files of a program.

```esterel
module BLINK:
output LED;
loop emit LED; pause; pause end
end module

module BLINK:   % error: `BLINK` is declared above
...
```

Rename one of them. If both files describe the same module, give the compiler
only one of them.

A `run` of a module that the program does not declare.

`run M` copies the body of module `M` in place. The program must declare `M`,
in this file or in another file given with it:

```sh
rotenfels check peoplecounter.strl counter.strl conditioner.strl
```

Check the spelling: module names are case-sensitive.

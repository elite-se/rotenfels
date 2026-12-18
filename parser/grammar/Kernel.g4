// The broadcasting calculus of Berry's constructive semantics, as the lecture
// writes it, in two levels (PLAN.md, section 4.3):
//
// - the kernel:  0  1  k  !s  s ? p, q  s ⊃ p  p; q  p | q  p*  {p}  ↑p  p \ s
// - the compact kernel adds the abbreviations of the lecture's slide 359:
//   s ≫ p (abort), s > p (weak abort), s ⇒ p (await), each also immediate
//   with a dot (s ·≫ p), and s ·⊃ p (immediate suspend).
//
// One grammar reads both; a check after parsing rejects abbreviations where
// only the kernel is allowed, and shows their expansion. Every operator has
// an ASCII spelling too.
//
// The levels of precedence are those of the printer (core/src/kernel/mod.rs),
// loosest first: present, parallel, sequence, prefix and postfix, atom.
grammar Kernel;

kernel
    : term EOF
    ;

term
    : present
    | parallel
    ;

present
    : signal=ID '?' then=sequence ',' otherwise=sequence
    ;

parallel
    : sequence (PAR sequence)*
    ;

sequence
    : prefix (';' prefix)*
    ;

prefix
    : signal=ID immediate=IMMEDIATE? op=(SUSPEND | ABORT | WEAK_ABORT | AWAIT) body=postfix   # guarded
    | SHIFT body=postfix                                                                        # shift
    | body=postfix '\\' signal=ID                                                               # local
    | postfix                                                                                   # plain
    ;

// `p*`, `p**`: a loop of a loop is legal, if pointless.
postfix
    : primary STAR*
    ;

primary
    : '(' term ')'          # paren
    | '{' term '}'          # trap
    | code=INT              # code
    | '!' signal=ID         # emit
    ;

// ------------------------------------------------------------------ tokens

PAR        : '|' ;
STAR       : '*' ;
SUSPEND    : '⊃' | ':>' ;
ABORT      : '≫' | '>>' ;
WEAK_ABORT : '>' ;
AWAIT      : '⇒' | '=>' ;
IMMEDIATE  : '·' | '.' ;
SHIFT      : '↑' | '^' ;

INT : [0-9]+ ;
ID  : [a-zA-Z_] [a-zA-Z0-9_]* ;

LINE_COMMENT : '%' ~[\r\n]* -> skip ;
WS           : [ \t\r\n\f]+ -> skip ;

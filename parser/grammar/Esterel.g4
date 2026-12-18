// Esterel v5, as in "The Esterel v5 Language Primer" (v5.91).
//
// The grammar is permissive where a check after parsing can give a better
// message than a syntax error. Lowering to the AST is in src/v5/lower.rs.
grammar Esterel;

program
    : module* EOF
    ;

// `end module` or a period ends a module.
module
    : 'module' name=ID ':' declaration* body=statement? ('end' 'module' | '.')
    ;

// ---------------------------------------------------------------- declarations

declaration
    : direction=('input' | 'output' | 'inputoutput' | 'return') signalDecl (',' signalDecl)* ';'  # interface
    | 'sensor' sensorDecl (',' sensorDecl)* ';'                                                 # sensors
    | 'relation' relationItem (',' relationItem)* ';'                                           # relations
    | 'type' ID (',' ID)* ';'                                                                   # types
    | 'constant' constantDecl (',' constantDecl)* ';'                                           # constants
    | 'function' functionDecl (',' functionDecl)* ';'                                           # functions
    | 'procedure' procedureDecl (',' procedureDecl)* ';'                                        # procedures
    | 'task' procedureDecl (',' procedureDecl)* ';'                                             # tasks
    ;

// `S`, `S : integer`, `S := 0 : integer`, `S : combine integer with +`.
signalDecl
    : name=ID (':=' init=expr)? (':' signalType)?
    ;

signalType
    : 'combine' ty=ID 'with' combineFn
    | ty=ID
    ;

combineFn
    : ID | '+' | '*' | 'and' | 'or'
    ;

sensorDecl
    : name=ID ':' ty=ID
    ;

// `A # B # C` (at most one present) or `A => B` (A implies B). The lecture
// writes `->` for `=>`; both are read, and a later check can tell them apart.
relationItem
    : ID ('#' ID)+                    # exclusion
    | ID op=('=>' | '->') ID          # implication
    ;

constantDecl
    : ID (',' ID)* ('=' value=expr)? ':' ty=ID
    ;

functionDecl
    : name=ID '(' (ID (',' ID)*)? ')' ':' result=ID
    ;

// `P(integer)(boolean)`: reference parameters, then value parameters.
procedureDecl
    : name=ID '(' refs=typeList? ')' '(' values=typeList? ')'
    ;

typeList
    : ID (',' ID)*
    ;

// ------------------------------------------------------------------ statements

// `||` binds looser than `;`.
statement
    : sequence ('||' sequence)*
    ;

sequence
    : atom (';' atom)* ';'?
    ;

atom
    : 'nothing'                                                                    # nothing
    | 'pause'                                                                      # pause
    | 'halt'                                                                       # halt
    | 'emit' signal=ID ('(' value=expr ')')?                                       # emit
    | 'sustain' signal=ID ('(' value=expr ')')?                                    # sustain
    | 'present' presentBody 'end' 'present'?                                       # present
    | 'if' expr 'then' then=statement? elsifPart* ('else' otherwise=statement?)? 'end' 'if'?  # if
    | 'loop' body=statement 'end' 'loop'?                                          # loop
    | 'loop' body=statement 'each' delay                                           # loopEach
    | 'repeat' count=expr 'times' body=statement 'end' 'repeat'?                   # repeat
    | 'abort' body=statement 'when' abortHandlers                                  # abort
    | 'weak' 'abort' body=statement 'when' abortHandlers                           # weakAbort
    | 'await' awaitBody                                                            # await
    | 'every' delay 'do' body=statement 'end' 'every'?                             # every
    | 'suspend' body=statement 'when' delay                                        # suspend
    | 'trap' trapDecl (',' trapDecl)* 'in' body=statement handler* 'end' 'trap'?   # trap
    | 'exit' trap=ID ('(' value=expr ')')?                                         # exit
    | 'signal' signalDecl (',' signalDecl)* 'in' body=statement 'end' 'signal'?    # localSignal
    | 'var' varGroup (',' varGroup)* 'in' body=statement 'end' 'var'?              # var
    | target=ID ':=' value=expr                                                    # assign
    | 'call' procedure=ID '(' (ID (',' ID)*)? ')' '(' (expr (',' expr)*)? ')'      # call
    | 'run' runTarget ('[' renaming (';' renaming)* ']')?                          # run
    | '[' statement ']'                                                            # block
    ;

// `present S then p else q` or `present case S1 do p1 case S2 do p2 else q`.
presentBody
    : test=sigTest ('then' then=statement?)? ('else' otherwise=statement?)?        # presentThen
    | presentCase+ ('else' otherwise=statement?)?                                  # presentCases
    ;

presentCase
    : 'case' test=sigTest ('do' body=statement?)?
    ;

elsifPart
    : 'elsif' expr 'then' statement?
    ;

// `when d`, `when d do q end abort`, `when case d1 do p1 ... end abort`.
abortHandlers
    : delay ('do' recovery=statement 'end' 'abort'?)?                              # abortSingle
    | abortCase+ 'end' 'abort'?                                                    # abortCases
    ;

abortCase
    : 'case' delay ('do' body=statement)?
    ;

// `await d`, `await d do p end await`, `await case d1 do p1 ... end await`.
awaitBody
    : delay ('do' body=statement 'end' 'await'?)?                                  # awaitSingle
    | awaitCase+ 'end' 'await'?                                                    # awaitCases
    ;

awaitCase
    : 'case' delay ('do' body=statement)?
    ;

trapDecl
    : name=ID (':' ty=ID)?
    ;

handler
    : 'handle' trap=ID 'do' body=statement
    ;

// `x := 0, y : integer` declares `x` and `y` as integers.
varGroup
    : varItem (',' varItem)* ':' ty=ID
    ;

varItem
    : name=ID (':=' init=expr)?
    ;

// `run M` or `run NEW / M`.
runTarget
    : name=ID ('/' module_=ID)?
    ;

// `signal A / B, C / D` renames A to B... in the instantiated module.
renaming
    : kind=('signal' | 'constant' | 'type' | 'function' | 'procedure' | 'task') renameItem (',' renameItem)*
    ;

renameItem
    : actual=renameActual '/' formal=ID
    ;

renameActual
    : ID | INT | FLOAT | STRING | 'true' | 'false' | '+' | '-' | '*' | '/' | 'and' | 'or' | 'not'
    ;

// ------------------------------------------------------------- signal tests

// The delay of `await`, `abort`, `every`, `each` and `suspend`: `S`,
// `immediate S`, `3 S` or `[S and not T]`.
delay
    : 'immediate' sigTest                         # immediateDelay
    | sigTest                                     # plainDelay
    | count=expr sigTest                          # countDelay
    ;

// Anything but a single name or `tick` needs brackets.
sigTest
    : ID                                          # sigName
    | 'tick'                                      # sigTick
    | '[' sigExpr ']'                             # sigBracket
    ;

sigExpr
    : 'not' sigExpr                               # sigNot
    | sigExpr 'and' sigExpr                       # sigAnd
    | sigExpr 'or' sigExpr                        # sigOr
    | '(' sigExpr ')'                             # sigParen
    | '[' sigExpr ']'                             # sigNested
    | ID                                          # sigAtom
    | 'tick'                                      # sigAtomTick
    ;

// ----------------------------------------------------------------- data

expr
    : '(' expr ')'                                            # paren
    | value=(INT | FLOAT | STRING | 'true' | 'false')         # literal
    | '?' signal=ID                                           # signalValue
    | '??' trap=ID                                            # trapValue
    | function=ID '(' (expr (',' expr)*)? ')'                 # apply
    | ID                                                      # name
    | op=('-' | 'not') expr                                   # unary
    | expr op=('*' | '/' | 'mod') expr                        # binary
    | expr op=('+' | '-') expr                                # binary
    | expr op=('=' | '<>' | '<' | '<=' | '>' | '>=') expr     # binary
    | expr op='and' expr                                      # binary
    | expr op='or' expr                                       # binary
    ;

// ----------------------------------------------------------------- tokens

FLOAT   : [0-9]+ '.' [0-9]* ([eE] [+-]? [0-9]+)? [fF]?
        | '.' [0-9]+ ([eE] [+-]? [0-9]+)? [fF]?
        ;
INT     : [0-9]+ ;
STRING  : '"' ( '""' | ~["\r\n] )* '"' ;
ID      : [a-zA-Z] [a-zA-Z0-9_]* ;

// `%{ ... }%` spans lines; `%` comments out the rest of a line.
BLOCK_COMMENT : '%{' .*? '}%' -> skip ;
LINE_COMMENT  : '%' ~[\r\n]* -> skip ;
WS            : [ \t\r\n\f]+ -> skip ;

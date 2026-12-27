# FEAR Textual IR
## Language and Serialization Specification

**Status:** Draft  
**Format:** FEAR textual intermediate representation  
**Purpose:** Human-readable representation of FEAR modules  

---

# 1. Introduction

FEAR Textual IR is a textual representation of FEAR intermediate representation (IR) modules.

The format is designed to provide:

- Human-readable representation of IR.
- Deterministic serialization.
- Parsing and reconstruction of IR modules.
- Representation of functions, declarations, globals, basic blocks and instructions.
- Explicit control-flow representation.
- Explicit SSA value references.
- Compatibility with external tools that inspect or transform IR.
- A stable interchange format between FEAR components.

The format represents the structure of an IR module rather than source-language syntax.

It is not intended to preserve source-level information such as variable names, comments, source formatting or original source expressions.

## 1.1. Terminotracingy

The following terms are used throughout this document.

| Term | Description |
|---|---|
| Module | Top-level IR container. |
| Global | Module-level global object. |
| Function | Function definition or declaration. |
| Function declaration | Function signature without a body. |
| Function definition | Function signature with a body. |
| Basic block | A node in the function control-flow graph. |
| Block parameter | An SSA value defined at a basic block entry. |
| Instruction | An operation contained in a basic block. |
| Result | An SSA value produced by an instruction. |
| Operand | An SSA value consumed by an instruction. |
| Symbol | A module-level function or global identifier. |
| Linkage | Visibility and linkage semantics of a symbol. |
| Calling convention | Calling convention associated with a function. |

## 1.2. Conformance

An implementation may conform to this specification in one of two ways:

**Parser conformance**

An implementation accepts valid textual IR and reconstructs the corresponding IR module.

**Printer conformance**

An implementation serializes an IR module into valid textual IR according to the canonical formatting rules.

A complete implementation SHOULD support both.

The canonical printer output is the preferred representation for persistent storage, snapshots, debugging output and version-control diffs.

---

# 2. File Structure

A textual IR file represents exactly one module.

The top-level structure is:

```fear
module "module_name"

<module items>
```

A module consists of:

1. Module header.
2. Zero or more global declarations.
3. Zero or more function declarations.
4. Zero or more function definitions.

The order of globals, declarations and definitions in the input does not define their semantic identity.

A module MAY contain forward references to functions and globals, provided that the referenced symbols are defined elsewhere in the module.

## 2.1. Example

```fear
module "example"

global @counter internal writable align 4 size 4 = bytes [00 00 00 00]

declare @puts(ptr) -> i32

define @main() -> i32 {
bb0:
  %0 = iconst i32 0
  store @counter, %0
  %1 = load i32 @counter
  ret %1
}
```

The example illustrates the general module structure. The exact operand forms accepted by individual instructions are defined in Section 9.

---

# 3. Lexical Structure

The textual representation is token-based.

Whitespace separates tokens but is otherwise insignificant, except inside string literals.

## 3.1. Character Encoding

The file SHOULD be encoded using UTF-8.

Identifiers and keywords use ASCII syntax.

String literals may contain UTF-8 characters.

Non-ASCII characters in strings are preserved as characters rather than being converted to hexadecimal escape sequences.

## 3.2. Whitespace

Whitespace includes:

- Space (`U+0020`).
- Horizontal tab (`U+0009`).
- Carriage return (`U+000D`).
- Line feed (`U+000A`).

Whitespace separates tokens.

Whitespace outside string literals has no semantic meaning.

The canonical printer uses spaces for indentation and line feeds between instructions.

## 3.3. Comments

A semicolon (`;`) starts a comment.

A comment extends from the semicolon to the end of the current line.

```fear
; This is a comment.

define @main() -> i32 {
bb0:
  %0 = iconst i32 42 ; inline comment
  ret %0
}
```

Semicolons inside string literals are ordinary characters.

Comments are ignored by the parser and are not preserved by the printer.

## 3.4. Punctuation

The following characters are structural punctuation:

```fear
( ) , : = { }
```

Their meanings are context-dependent:

| Token | Meaning |
|---|---|
| `(` | Begins a parameter or operand list. |
| `)` | Ends a parameter or operand list. |
| `,` | Separates list elements. |
| `:` | Separates block labels and block parameters. |
| `=` | Introduces an instruction result or global initializer. |
| `{` | Begins a function body. |
| `}` | Ends a function body. |

The sequence `->` is a single word token and represents the function return type separator.

## 3.5. Word Tokens

A word token consists of one or more characters from the following set:

```fear
A-Z
a-z
0-9
_
.
$
%
-
+
#
>
```

Examples:

```fear
module
define
i32
fadd
bb0
%12
linkage
callconv
0xFF
```

The lexer does not assign semantic meaning to a word token. Its meaning is determined by the parser in the current syntactic context.

## 3.6. Symbols

Symbols identify module-level entities such as functions and globals.

A symbol starts with `@`.

Two forms are supported.

### Unquoted symbols

An unquoted symbol consists of `@` followed by a non-empty sequence of ASCII alphanumeric characters or the following characters:

```fear
_ . $
```

Examples:

```fear
@main
@printf
@global
@.str0
@internal_symbol
```

### Quoted symbols

A quoted symbol consists of `@` followed by a string literal.

```fear
@"symbol with spaces"
@"operator+"
@"some-global"
```

Quoted symbols are used when the symbol name cannot be represented using the unquoted form.

The symbol's semantic name does not include the leading `@` or the quotation marks.

## 3.7. String Literals

A string literal is enclosed in double quotes.

```fear
"hello"
"hello world"
"line\nbreak"
```

The following escape sequences are supported:

| Escape | Meaning |
|---|---|
| `\"` | Double quote |
| `\\` | Backslash |
| `\n` | Line feed |
| `\r` | Carriage return |
| `\t` | Horizontal tab |
| `\xNN` | Character with hexadecimal value `NN` |

`NN` represents exactly two hexadecimal digits.

Examples:

```fear
"hello\nworld"
"quote: \""
"path: C:\\temp"
"\x00"
```

Characters that do not require escaping SHOULD be emitted directly.

The canonical printer escapes control characters and quotation marks.

A string literal is a sequence of characters, not necessarily a null-terminated byte sequence. Null termination is a property of the global initializer or the consuming operation.

## 3.8. Character Literals

Character literals are enclosed in single quotes.

```fear
'A'
'0'
'\n'
'\t'
'\0'
'\x41'
'\\'
'\''
```

Character literals represent one ASCII character or one supported escape sequence.

Their value is converted to an integer before being used as an integer literal.

Non-ASCII character literals are not supported in the current format.

---

# 4. Grammar

```ebnf
module =
    module_header,
    { module_item } ;

module_header =
    "module",
    string_literal ;

module_item =
      global_definition
    | function_declaration
    | function_definition ;

global_definition =
    "global",
    symbol,
    linkage,
    { global_attribute },
    [ global_initializer ] ;

global_attribute =
      "writable"
    | "tls"
    | "align", integer
    | "size", integer ;

global_initializer =
    "=",
    (
        zeroinit_initializer
      | bytes_initializer
      | cstring_initializer
    ) ;

zeroinit_initializer =
    "zeroinit" ;

bytes_initializer =
    "bytes",
    "[",
    { hex_byte },
    "]" ;

cstring_initializer =
    "cstring",
    string_literal ;

function_declaration =
    "declare",
    function_signature,
    [ function_attributes ] ;

function_definition =
    "define",
    function_signature,
    [ function_attributes ],
    function_body ;

function_signature =
    symbol,
    "(",
    [ type_list ],
    ")",
    "->",
    type ;

type_list =
    type,
    { ",", type } ;

function_attributes =
    function_attribute,
    { function_attribute } ;

function_attribute =
      "linkage", "(", linkage, ")"
    | "callconv", "(", calling_convention, ")" ;

function_body =
    "{",
    basic_block,
    { basic_block },
    "}" ;

basic_block =
    block_label,
    [ block_parameters ],
    ":",
    { instruction_line } ;

block_label =
    block_identifier ;

block_parameters =
    "(",
    block_parameter,
    { ",", block_parameter },
    ")" ;

block_parameter =
    value_identifier,
    ":",
    type ;

instruction_line =
      result_assignment, value_instruction
    | [ result_assignment ], call_instruction
    | void_instruction ;

result_assignment =
    value_identifier,
    "=" ;

value_instruction =
      iconst_inst
    | fconst_inst
    | undef_inst
    | int_binop_inst
    | float_binop_inst
    | int_unop_inst
    | float_unop_inst
    | cmp_inst
    | fcmp_inst
    | alloca_inst
    | nalloca_inst
    | load_inst
    | ptroffset_inst
    | elementptr_inst
    | cast_inst
    | select_inst
    | globaddr_inst ;

void_instruction =
      store_inst
    | br_inst
    | condbr_inst
    | ret_inst
    | unreachable_inst
    | debugtrap_inst  ;

iconst_inst =
    "iconst", type, integer_literal ;

fconst_inst =
    "fconst", float_type, floating_point_literal ;

undef_inst =
    "undef", type ;

int_binop_inst =
    int_binop, int_type, operand, ",", operand ;

int_binop =
      "add" | "sub" | "mul"
    | "sdiv" | "udiv" | "srem" | "urem"
    | "and" | "or" | "xor"
    | "shl" | "lshr" | "ashr" ;

float_binop_inst =
    float_binop, float_type, operand, ",", operand ;

float_binop =
    "fadd" | "fsub" | "fmul" | "fdiv" | "frem" ;

int_unop_inst =
    int_unop, int_type, operand ;

int_unop =
    "neg" | "not" | "clz" | "ctz" | "popcnt" | "bswap";

float_unop_inst =
    "fneg", float_type, operand ;

cmp_inst =
    "cmp", int_cmp, explicit_operand, ",", explicit_operand ;

fcmp_inst =
    "fcmp", float_cmp, explicit_operand, ",", explicit_operand ;

alloca_inst =
    "alloca", type ;

nalloca_inst =
    "nalloca", type, ",", integer ;

load_inst =
    ( "load" | "load.volatile" ), type, value_identifier ;

store_inst =
    ( "store" | "store.volatile" ), value_identifier, ",", explicit_operand ;

ptroffset_inst =
    "ptroffset", value_identifier, ",", explicit_operand ;

elementptr_inst =
    "elementptr", type, ",", value_identifier, ",", explicit_operand ;

cast_inst =
    "cast", explicit_operand, cast_kind, type ;

select_inst =
    "select", type, operand, ",", operand, ",", operand ;

globaddr_inst =
    "globaddr", symbol ;

debugtrap_inst =
    "debugtrap" ;

call_instruction =
      direct_call_inst
    | indirect_call_inst ;

direct_call_inst =
    "call", type, symbol, "(", [ operand_list ], ")" ;

indirect_call_inst =
    "indcall", [ calling_convention ], operand, type, "(", [ typed_operand_list ], ")" ;

br_inst =
    "br", branch_target ;

condbr_inst =
    "condbr", operand, ",", branch_target, ",", branch_target ;

ret_inst =
    "ret", [ operand ] ;
    
unreachable_inst =
    "unreachable" ;

branch_target =
    block_identifier,
    [ "(", [ operand_list ], ")" ] ;

operand_list =
    operand,
    { ",", operand } ;

typed_operand_list =
    operand_list ;

linkage =
    "external" | "internal" | "weak" | "default" ;

calling_convention =
    "c" | "msabi" | "sysv" | "default" ;

int_cmp =
      "eq" | "ne"
    | "slt" | "sle" | "sgt" | "sge"
    | "ult" | "ule" | "ugt" | "uge" ;

float_cmp =
      "ord" | "oeq" | "one" | "olt" | "ole" | "ogt" | "oge"
    | "uno" | "ueq" | "une" | "ult" | "ule" | "ugt" | "uge" ;

cast_kind =
      "zext" | "sext" | "trunc" | "bitcast"
    | "sitofp" | "uitofp" | "fptosi" | "fptoui"
    | "fpromote" | "ftrunc"
    | "inttoptr" | "ptrtoint" ;

type =
    int_type | float_type | "ptr" | "void" ;

int_type =
    "i1" | "i8" | "i16" | "i32" | "i64" ;

float_type =
    "f32" | "f64" ;

symbol =
      "@", unquoted_symbol_char, { unquoted_symbol_char }
    | "@", string_literal ;

value_identifier =
    "%", word_char, { word_char } ;

block_identifier =
    "bb", digit, { digit } ;

operand =
    [ type ],
    (
        value_identifier
      | constant_literal
    ) ;

explicit_operand =
    operand ;

typed_operand =
    operand ;

contextual_constant =
    constant_literal ;

constant_literal =
      integer_literal
    | floating_point_literal ;

integer_literal =
      decimal_integer
    | hexadecimal_integer
    | character_literal ;

floating_point_literal =
      decimal_float
    | decimal_integer ;

integer =
      decimal_integer
    | hexadecimal_integer ;

hex_byte =
    hexadecimal_digit, hexadecimal_digit ;

decimal_integer =
    [ "+" | "-" ],
    digit, { digit } ;

hexadecimal_integer =
    [ "+" | "-" ],
    "0x",
    hexadecimal_digit, { hexadecimal_digit } ;

decimal_float =
    [ "+" | "-" ],
    digit, { digit },
    (
        ".", digit, { digit }, [ exponent ]
      | exponent
    ) ;

exponent =
    ( "e" | "E" ), [ "+" | "-" ], digit, { digit } ;

string_literal =
    '"', { string_char | string_escape }, '"' ;

string_escape =
      "\\n"
    | "\\r"
    | "\\t"
    | '\\"'
    | "\\\\"
    | "\\x", hexadecimal_digit, hexadecimal_digit ;

character_literal =
    "'", ( ascii_char | character_escape ), "'" ;

character_escape =
      "\\n"
    | "\\r"
    | "\\t"
    | "\\0"
    | "\\\\"
    | "\\'" ;

string_char =
    ? any UTF-8 character except '"' and '\' and line break ? ;

ascii_char =
    ? any ASCII character (U+0000..U+007F) except "'" and '\' ? ;

unquoted_symbol_char =
    ascii_alphanumeric | "_" | "." | "$" ;

word_char =
    ascii_alphanumeric | "_" | "." | "$" | "%" | "-" | "+" | "#" | ">" ;

ascii_alphanumeric =
    ? "A".."Z" | "a".."z" | "0".."9" ? ;

digit =
    "0" | "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" ;

hexadecimal_digit =
      digit
    | "a" | "b" | "c" | "d" | "e" | "f"
    | "A" | "B" | "C" | "D" | "E" | "F" ;
```

---

# 5. Module Header

The module header identifies the module.

Syntax:

```fear
module "name"
```

Example:

```fear
module "math"
```

The module name is a string literal.

It is not a global symbol and MUST NOT be prefixed with `@`.

The module name is metadata and does not affect function or global symbol resolution.

A module contains one module header.

---

# 6. Global Objects

Global objects are declared at module scope.

Syntax:

```fear
global @name linkage [attributes] [= initializer]
```

Example:

```fear
global @counter internal writable align 4 size 4 = bytes [00 00 00 00]
```

## 6.1. Linkage

Every global declaration MUST specify a linkage that determines the visibility and linkage behavior of the declared global entity.

The following linkage values are recognized:

| Keyword | Description |
|---|---|
| `external` | Declares an externally linked entity. The entity may be referenced from other modules and may be resolved by the linker. |
| `internal` | Declares an entity whose linkage is restricted to the current module. It MUST NOT be exposed as an externally linkable symbol. |
| `weak` | Declares a weakly linked entity. A linker may prefer a strong definition over a weak definition when resolving symbols. |
| `default` | A special keyword that resolves to the default variant. |

The `default` keyword is an alias for `Linkage::default()` and MUST NOT be treated as an independent linkage kind.

The default linkage variant is determined by the Rust `Default` implementation for `Linkage`. Implementations MUST NOT assume that `default` always corresponds to a particular variant unless that behavior is explicitly guaranteed by the specification.

## 6.2. Attributes

### `writable`

Marks the global as writable.

```fear
global @counter internal writable
```

When omitted, the parser initializes the writable flag to `false`.

### `tls`

Marks the global as thread-local storage.

```fear
global @thread_counter internal tls
```

When omitted, the parser initializes the TLS flag to `false`.

### `align`

Specifies the global alignment.

```fear
global @data internal align 16
```

The alignment is an unsigned integer parsed as `usize`.

When omitted, the parser initializes alignment to `1`.

Alignment validity beyond integer parsing is a semantic property of the IR and SHOULD be checked by the verifier.

### `size`

Specifies the global object size.

```fear
global @buffer internal size 128
```

The size is an unsigned integer parsed as `usize`.

When omitted, the parser initializes size to `0`.

The relationship between declared size, initializer size and alignment is governed by the IR verifier and global object semantics.

## 6.3. Initializers

### Zero initializer

```fear
global @data internal align 4 size 4 = zeroinit
```

The `zeroinit` keyword specifies that the global is initialized with zero-filled data.

The initializer represents a sequence of zero bytes whose length is determined by the global's size.

Examples:

```fear
= zeroinit
```

### Byte initializer

```fear
global @data internal align 4 size 4 = bytes [DE AD BE EF]
```

The `bytes` keyword is followed by zero or more hexadecimal byte tokens.

Each byte consists of exactly two hexadecimal digits.

Examples:

```fear
= bytes [00]
= bytes [00 01 02 03]
= bytes [DE AD BE EF]
```

The initializer represents the specified sequence of bytes.

The parser does not infer a type from the byte sequence.

The global's size and alignment remain separate properties.

### C-string initializer

```fear
global @message internal size 6 = cstring "hello"
```

The initializer contains a string literal.

The exact storage representation, including null termination, is determined by the FEAR global initializer semantics.

A `cstring` initializer is not interchangeable with an arbitrary byte initializer.

## 6.4. Global Examples

```fear
global @counter internal writable align 4 size 4 = bytes [00 00 00 00]

global @constant internal align 8 size 8 = bytes [2A 00 00 00 00 00 00 00]

global @message internal align 1 size 6 = cstring "hello"

global @thread_state internal writable tls align 8 size 8

global @"global with spaces" internal writable size 16
```

## 6.5. Global Constraints

A conforming producer SHOULD ensure:

- Every global has a unique symbol name.
- Alignment is valid for the target and IR.
- Size is consistent with the initializer.
- The initializer representation is valid for the declared object.
- TLS is used only where supported by the target and execution model.

A conforming consumer SHOULD run the IR verifier after parsing.

---

# 7. Functions

Functions are module-level symbols.

A function is represented by either a declaration or a definition.

## 7.1. Function Declaration

Syntax:

```fear
declare @name(parameter_types) -> return_type
```

Example:

```fear
declare @puts(ptr) -> i32
declare @abort() -> void
declare @memcpy(ptr, ptr, i64) -> ptr
```

A declaration contains no function body.

It defines the function's signature and attributes.

## 7.2. Function Definition

Syntax:

```fear
define @name(parameter_types) -> return_type {
    ...
}
```

Example:

```fear
define @add(i32, i32) -> i32 {
bb0(%0: i32, %1: i32):
  %2 = add i32 %0, %1
  ret %2
}
```

The function body consists of basic blocks.

## 7.3. Function Attributes

```fear
define @main() -> i32 linkage(internal) callconv(C) {
bb0:
  %0 = iconst i32 0
  ret %0
}
```

Supported attributes:

| Attribute | Description |
|---|---|
| `linkage(...)` | Function linkage. |
| `callconv(...)` | Function calling convention. |

Each attribute is represented as a name followed by a parenthesized value.

The parser rejects duplicate function attributes.

Unknown function attributes are invalid.

When an attribute is omitted, the parser uses the corresponding default:

- Linkage: `External`.
- Calling convention: `C`.

The canonical printer may omit default-valued attributes.

The exact textual values of linkage and calling convention are determined by their FEAR enum parsers.

## 7.4. Function Signature Rules

A function signature contains:

1. Function symbol.
2. Parameter type list.
3. Return type.

The parameter list may be empty.

```fear
define @empty() -> void {
bb0:
  ret
}
```

Parameter names are not part of the function signature.

Function arguments are represented through the entry block's parameters.

## 7.5. Function Arguments and Entry Block

The entry block represents the initial execution point of a function.

Function arguments are represented by entry block parameters.

Example:

```fear
define @sum(i32, i32) -> i32 {
bb0(%0: i32, %1: i32):
  %2 = add i32 %0, %1
  ret %2
}
```

The entry block parameter types SHOULD match the function signature parameter types in both number and order.

This relationship is a semantic invariant and SHOULD be verified after parsing.

---

# 8. SSA Values and Basic Blocks

The function body uses an SSA-style value representation.

Each value is identified by a `%`-prefixed identifier.

Each basic block is identified by a `bb`-prefixed identifier.

## 8.1. SSA Value Identifiers

Syntax:

```fear
%0
%1
%42
```

A value identifier is local to its function.

It is not a module-level symbol.

Values are introduced by:

- Basic block parameters.
- Instructions that produce a result.

A value MUST be defined before it is used, except where the IR explicitly supports a different definition mechanism.

A value identifier MUST uniquely identify one SSA definition within its function.

## 8.2. Basic Block Identifiers

Syntax:

```fear
bb0:
bb1:
bb42:
```

Block identifiers are local to their function.

A block identifier is not a global symbol.

Each basic block MUST have a unique identifier within its function.

## 8.3. Block Parameters

Block parameters define SSA values at the beginning of a block.

Syntax:

```fear
bb1(%2: i32, %3: ptr):
```

Each block parameter consists of:

1. Value identifier.
2. Colon.
3. Type.

Multiple parameters are comma-separated.

Example:

```fear
bb0:
  %0 = iconst i32 42
  br bb1(%0)

bb1(%1: i32):
  %2 = add i32 %1, %1
  ret %2
```

The target block receives values through its block parameters.

The number and types of branch arguments SHOULD match the target block parameter list.

## 8.4. Block Ordering

Block ordering in the textual representation does not define control-flow semantics.

Control flow is determined by terminator instructions.

A parser MUST NOT interpret the next textual block as the implicit successor of the current block.

## 8.5. Block Parameters and SSA

Block parameters are the explicit representation of values entering a basic block.

They serve the role commonly associated with phi nodes in traditional SSA representations.

The textual format does not define a separate `phi` instruction.

---

# 9. Instructions

Instructions are written one per line.

An instruction that produces an SSA result uses the following form:

```fear
%result = opcode ...
```

An instruction without a result uses:

```fear
opcode ...
```

The opcode determines the instruction semantics.

This section defines the instruction spellings emitted by the current printer.

## 9.1. Constants

FEAR Textual IR supports integer and floating-point constants. Constants MAY be represented either as explicit constant instructions or as inline operands of other instructions.

### 9.1.1. Integer Constants

Integer constants are represented using an integer type followed by an integer literal.

Explicit constant instruction syntax:

```fear
%result = iconst TYPE INTEGER_LITERAL
```

Examples:

```fear
%0 = iconst i32 42
%1 = iconst i32 -42
%2 = iconst i32 0x2A
%3 = iconst i64 0x1000
%4 = iconst i8 0b1111
%5 = iconst i8 'A'
```

The operand supports four representations:

**Decimal integer literal**

```fear
%0 = iconst i32 42
%1 = iconst i64 -100
%2 = iconst i8 127
```

Decimal literals represent signed integer numeric values.

**Hexadecimal integer literal**

```fear
%0 = iconst i32 0xFF
%1 = iconst i64 0x1000
%2 = iconst i32 -0x10
```

Hexadecimal literals represent integer numeric values. Hexadecimal digits are case-insensitive.

**Binary integer literal**

```fear
%0 = iconst i8 0b1111
%1 = iconst i32 0b101010
%2 = iconst i32 -0b1000
```

Binary literals represent integer numeric values using base-2 digits (`0` and `1`).

**Character literal**

```fear
%0 = iconst i8 'A'
%1 = iconst i8 '0'
%2 = iconst i8 '\n'
%3 = iconst i8 '\x41'
```

Character literals represent one ASCII character or one supported escape sequence. Their value is converted to its corresponding ASCII integer value before conversion to the specified integer type.

Integer literals are converted to the specified integer type according to FEAR integer conversion rules.

### 9.1.2. Floating-Point Constants

Floating-point constants are represented using a floating-point type followed by a floating-point literal.

Explicit constant instruction syntax:

```fear
%result = fconst TYPE FLOAT_LITERAL
```

Examples:

```fear
%0 = fconst f64 42.0
%1 = fconst f64 42
```

The operand supports three representations:

**Decimal floating-point literal**

```fear
%0 = fconst f32 42.0
%1 = fconst f64 -3.141592653589793
%2 = fconst f64 1.0e10
```

Decimal literals represent floating-point numeric values and are converted to the specified floating-point type.

**Integer literal**

```fear
%0 = fconst f32 42
%1 = fconst f64 -100
%2 = fconst f64 0
```

Decimal and integer literals specify numeric values.

### 9.1.3. Operands and Type Annotations

An instruction operand represents either an SSA value reference or an inline constant.

An operand MAY optionally be prefixed with an explicit type annotation.

General syntax:

```fear
[TYPE] OPERAND
```

An operand consists of:

- An optional type annotation.
- Either an SSA value reference or a constant literal.

Examples:

```fear
%0
i32 %0

42
i32 42

f32 %value
f32 3.14
```

Both typed and untyped operands are valid.

An SSA value reference obtains its type from its corresponding SSA definition. A constant literal obtains its type from an explicit type annotation or from the instruction context.

An explicit type annotation MUST match the actual or inferred type of the operand. Type annotations do not perform implicit conversions or alter the operand's type.

Examples:

```fear
%0 = add i32 %a, %b
%1 = add i32 i32 %a, i32 %b
%2 = add i32 i32 %a, 42
%3 = add i32 %a, i32 42
```

All four forms are valid and semantically equivalent when their operands have the required types.

The following form is invalid if `%a` does not have type `i32`:

```fear
%0 = add i32 i64 %a, 42
```

The literal syntax and interpretation MUST follow the rules defined in Sections 9.1.1 and 9.1.2, respectively.

### 9.1.4. Operand Type Inference

Operand type annotations are optional when the operand's type can be determined from its definition or instruction context.

The following rules apply:

**1. SSA Value References**

An SSA value reference always has a type determined by its definition.

Therefore, an explicit type annotation is never required for an SSA value reference.

If an annotation is present, it MUST match the SSA value's actual type.

**2. Inline Constants**

The type of an inline constant MAY be inferred from the instruction context.

If the instruction context unambiguously determines the constant's type, an explicit annotation is optional.

Otherwise, the type MUST be specified explicitly.

**3. Contextual Type Inference**

The following instruction contexts provide operand types:

- **Arithmetic and bitwise instructions** (`add`, `sub`, `mul`, `sdiv`, `udiv`, `srem`, `urem`, `fadd`, `fsub`, `fmul`, `fdiv`, `frem`, `and`, `or`, `xor`, `shl`, `lshr`, `ashr`, `neg`, `fneg`, `not`, `clz`, `ctz`, `popcnt`, `bswap`) — inferred from the explicit instruction type.
- **`select`** — the condition is inferred as `i1`, while `true_value` and `false_value` are inferred from the instruction type.
- **`condbr`** — the condition is inferred as `i1`, while branch arguments are inferred from the parameters of their respective target blocks.
- **`br`** — branch arguments are inferred from the parameters of the target block.
- **`call`** — arguments are inferred from the parameter types in the called function's signature.
- **`indcall`** — arguments are inferred from the explicitly declared parameter types in the indirect call signature.
- **`ret`** — the return value is inferred from the return type of the current function.
- **`cmp` and `fcmp`** — the second operand's type is inferred from the first operand's type.

**4. Contexts Without Sufficient Type Information**

When an operand's type cannot be inferred from its definition or instruction context, an inline constant MUST have an explicit type annotation.

Examples include:

- **`store` and `store.volatile`** — the stored value's type cannot be inferred from the pointer operand alone.
- **`ptroffset` and `elementptr`** — the offset type MUST be specified for inline constants.
- **`cast`** — the source type MUST be specified for inline constants.

An SSA value reference in these contexts does not require an explicit annotation because its type is known from its definition.

An explicit annotation MAY be provided in any of these contexts, but it MUST match the inferred or actual operand type.

### 9.1.5. Relationship with Explicit Constant Instructions

Inline constants do not introduce SSA definitions and do not require a separate result identifier.

For example:

```fear
%0 = iconst i32 42
%1 = add i32 %0, i32 10
```

The first instruction explicitly creates an SSA value. The second instruction uses an inline constant directly.

The following forms are semantically equivalent when they represent the same constant:

```fear
%0 = iconst i32 42
%1 = add i32 %0, %0
```

and:

```fear
%0 = add i32 42, 42
```

However, inline constants and explicit constant instructions are distinct textual constructs.

The printer MAY use inline constants where supported by the corresponding instruction representation. It MUST preserve the semantics of the original IR.

## 9.2. Undefined Values

```fear
%0 = undef i32
```

General syntax:

```fear
%result = undef TYPE
```

Produces an undefined value of the specified type.

The semantic behavior of undefined values is defined by the FEAR IR semantics.

An undefined value MUST NOT be treated as an ordinary integer or floating-point constant.

## 9.3. Binary Instructions

Binary instructions use:

```fear
%result = opcode TYPE %lhs, %rhs
```

Supported opcodes:

| Opcode | Operation |
|---|---|
| `add` | Integer addition |
| `sub` | Integer subtraction |
| `mul` | Integer multiplication |
| `sdiv` | Signed integer division |
| `udiv` | Unsigned integer division |
| `srem` | Signed integer remainder |
| `urem` | Unsigned integer remainder |
| `fadd` | Floating-point addition |
| `fsub` | Floating-point subtraction |
| `fmul` | Floating-point multiplication |
| `fdiv` | Floating-point division |
| `frem` | Floating-point remainder |
| `and` | Bitwise AND |
| `or` | Bitwise OR |
| `xor` | Bitwise XOR |
| `shl` | Left shift |
| `lshr` | tracingical right shift |
| `ashr` | Arithmetic right shift |

Examples:

```fear
%0 = add i32 %1, %2
%3 = sub i64 %4, %5
%6 = mul i32 %7, %8
%9 = sdiv i32 %10, %11
%12 = udiv i32 %13, %14

%15 = fadd f32 %16, %17
%18 = fmul f64 %19, %20

%21 = and i32 %22, %23
%24 = xor i64 %25, %26
%27 = shl i32 %28, %29
```

The `TYPE` operand specifies the operation type.

The operands MUST have types compatible with the operation.

The precise overflow, division-by-zero, shift and floating-point semantics are defined by the FEAR IR instruction semantics, not by the textual syntax.

## 9.4. Unary Instructions

Unary instructions operate on a single operand and produce one SSA result.

General syntax:

```fear
%result = opcode TYPE %operand
```

Supported opcodes:

| Opcode | Operation |
|---|---|
| `neg` | Integer negation |
| `fneg` | Floating-point negation |
| `not` | Bitwise NOT |
| `clz` | Count leading zeros |
| `ctz` | Count trailing zeros |
| `popcnt` | Count population (set bits) |
| `bswap` | Byte swap |

### Integer Negation

**`neg` — Integer Negation**

Performs two's-complement integer negation.

```fear
%0 = neg i32 %1
```

### Floating-Point Negation

**`fneg` — Floating-Point Negation**

Negates a floating-point value.

```fear
%0 = fneg f64 %1
```

### Bitwise NOT

**`not` — Bitwise NOT**

Inverts every bit of an integer operand.

```fear
%0 = not i32 %1
```

### Byte Swap

**`bswap` — Byte Swap**

Swaps the bytes of an integer operand.

```fear
%0 = bswap i32 %1
```

Examples:

- `bswap i16 0x1234` produces `0x3412`.
- `bswap i32 0x12345678` produces `0x78563412`.
- `bswap i64 0x0123456789ABCDEF` produces `0xEFCDAB8967452301`.

### Count Leading Zeros

**`clz` — Count Leading Zeros**

Counts the number of consecutive zero bits starting from the most significant bit of an integer operand.

```fear
%0 = clz i32 %1
```

The result is an integer representing the number of leading zero bits.

If the operand is zero, the result MUST equal the bit width of the operand.

Examples:

- `clz i8 0b00000001` produces `7`.
- `clz i8 0b00010000` produces `3`.
- `clz i32 0` produces `32`.

### Count Trailing Zeros

**`ctz` — Count Trailing Zeros**

Counts the number of consecutive zero bits starting from the least significant bit of an integer operand.

```fear
%0 = ctz i32 %1
```

The result is an integer representing the number of trailing zero bits.

If the operand is zero, the result MUST equal the bit width of the operand.

Examples:

- `ctz i8 0b00000001` produces `0`.
- `ctz i8 0b00010000` produces `4`.
- `ctz i32 0` produces `32`.

### Population Count

**`popcnt` — Population Count**

Counts the number of bits set to `1` in an integer operand.

```fear
%0 = popcnt i32 %1
```

The result is an integer representing the number of set bits in the operand.

Examples:

- `popcnt i8 0b00000000` produces `0`.
- `popcnt i8 0b00000001` produces `1`.
- `popcnt i8 0b11111111` produces `8`.
- `popcnt i32 0xFFFFFFFF` produces `32`.

All three instructions accept integer operands of any supported integer width.

### 9.5. Integer Comparison

```fear
%result = cmp CONDITION %lhs, %rhs
```

Performs an integer comparison between two operands and produces a boolean result.

Both operands MUST have the same integer type. The result MUST have type `i1`.

The comparison condition determines how the operands are interpreted and compared.

The following conditions are supported:

| Condition | Semantics |
|---|---|
| `eq` | Equal |
| `ne` | Not equal |
| `slt` | Signed less than |
| `sle` | Signed less than or equal |
| `sgt` | Signed greater than |
| `sge` | Signed greater than or equal |
| `ult` | Unsigned less than |
| `ule` | Unsigned less than or equal |
| `ugt` | Unsigned greater than |
| `uge` | Unsigned greater than or equal |

`eq` and `ne` compare integer values for equality and inequality, respectively, independently of signedness.

Signed conditions (`slt`, `sle`, `sgt`, `sge`) interpret operands as signed two's-complement integers.

Unsigned conditions (`ult`, `ule`, `ugt`, `uge`) interpret operands as unsigned integers.

The result is `1` if the comparison evaluates to true, or `0` otherwise.

**Examples:**

```fear
%0 = cmp eq %1, %2
%1 = cmp slt %2, %3
%2 = cmp uge %3, %4
```

The condition MUST be one of the supported textual values listed above. Any other condition is invalid.

### 9.6. Floating-Point Comparison

```fear
%result = fcmp CONDITION %lhs, %rhs
```

Performs a floating-point comparison between two operands and produces a boolean result.

Both operands MUST have the same floating-point type. The result MUST have type `i1`.

Floating-point comparisons follow IEEE 754 comparison behavior, including unordered comparisons involving NaN.

A comparison is **ordered** when neither operand is NaN. Otherwise, the comparison is **unordered**.

The following conditions are supported:

| Condition | Semantics |
|---|---|
| `ord` | True if both operands are not NaN |
| `oeq` | Ordered and equal |
| `one` | Ordered and not equal |
| `olt` | Ordered and less than |
| `ole` | Ordered and less than or equal |
| `ogt` | Ordered and greater than |
| `oge` | Ordered and greater than or equal |
| `uno` | True if either operand is NaN |
| `ueq` | Unordered or equal |
| `une` | Unordered or not equal |
| `ult` | Unordered or less than |
| `ule` | Unordered or less than or equal |
| `ugt` | Unordered or greater than |
| `uge` | Unordered or greater than or equal |

For ordered conditions, the comparison evaluates to false whenever either operand is NaN.

For unordered conditions, the comparison evaluates to true whenever either operand is NaN.

When neither operand is NaN, the underlying relational comparison is performed normally.

The result is `1` if the comparison evaluates to true, or `0` otherwise.

Positive zero (`+0.0`) and negative zero (`-0.0`) compare as equal.

**Examples:**

```fear
%0 = fcmp olt %1, %2
%1 = fcmp oeq %2, %3
%2 = fcmp uno %3, %4
```

The condition MUST be one of the supported textual values listed above. Any other condition is invalid.

## 9.7. Stack Allocation

### `alloca`

```fear
%result = alloca TYPE
```

Allocates storage for an object of the specified type.

Example:

```fear
%0 = alloca i32
```

The result is the pointer-like value representing the allocated storage.

### `nalloca`

```fear
%result = nalloca TYPE, COUNT
```

Allocates storage for a variable number of elements of the specified type.

Example:

```fear
%0 = nalloca i32, 16
```

The count operand determines the number of elements.

The allocation lifetime and failure semantics are defined by the underlying IR and execution model.

## 9.8. Memory Operations

### Load

```fear
%result = load TYPE %pointer
```

Loads a value of the specified type from memory.

Example:

```fear
%0 = load i32 %1
```

### Volatile load

```fear
%result = load.volatile TYPE %pointer
```

Performs a volatile load.

Example:

```fear
%0 = load.volatile i32 %1
```

### Store

```fear
store %pointer, %value
```

Stores a value to memory.

Example:

```fear
store %0, %1
```

### Volatile store

```fear
store.volatile %pointer, %value
```

Performs a volatile store.

Example:

```fear
store.volatile %0, %1
```

The pointer and value types MUST satisfy the memory operation's type requirements.

The memory model and volatile semantics are properties of the IR, not the textual format.

## 9.9. Pointer Offset

```fear
%result = ptroffset %base, %offset
```

Computes a pointer offset from a base pointer and an offset operand.

Example:

```fear
%0 = ptroffset %1, %2
```

The interpretation of the offset, including its unit and signedness, is defined by the FEAR instruction semantics.

## 9.10. Element Address Calculation

```fear
%result = elementptr TYPE, %base, %offset
```

Computes an element address relative to a base pointer.

Example:

```fear
%0 = elementptr i32, %1, %2
```

The specified type determines the element type used for address calculation.

The exact scaling and pointer semantics are defined by the FEAR IR.

## 9.11. Function Calls

```fear
%result = call TYPE @function(%arg0, %arg1, ...)
```

General syntax:

```fear
call RETURN_TYPE @FUNCTION(ARGUMENTS)
```

Example:

```fear
%0 = call i32 @add(%1, %2)
```

A call returning `void` has no result assignment:

```fear
call void @puts(%0)
```

An empty argument list is valid:

```fear
%0 = call i32 @get_value()
```

Calls refer to module-level function symbols.

The function signature, argument types, return type and calling convention MUST be compatible with the target function declaration or definition.

Variadic call semantics, where supported by the IR, are defined by the function signature and call implementation.

### Indirect Call

An indirect call invokes a function through an SSA value containing its address rather than through a module-level function symbol.

Syntax:

```fear
%result = indcall [CALLING_CONVENTION] %callee RETURN_TYPE (TYPED_ARGUMENTS)
```

General syntax:

```fear
indcall [CALLING_CONVENTION] %CALLEE RETURN_TYPE (TYPED_ARGUMENTS)
```

The calling convention is optional.

The callee is an SSA value and MUST have pointer type (`ptr`).

Unlike a direct `call`, an indirect call does not name a function symbol. Its function signature is written at the call site:

- The optional calling convention specifies the calling convention used for the call.
- The callee is an SSA value containing the function address.
- Each argument is written as an explicit type followed by an operand.
- The return type follows `->`.
- An empty argument list is valid.
- The return type may be `void`.

The calling convention MUST be a valid value accepted by the FEAR calling convention parser.

Examples:

```fear
%0 = indcall %fn i32 ()

%1 = indcall %fn i64 (i32 %a, i64 %b)

%2 = indcall %fn void (i32 42, i64 %b)

%3 = indcall fast %fn i32 (i32 %a)
```

An indirect call returning `void` MUST NOT have a result assignment:

```fear
indcall %fn void (ptr %message)
```

A non-default calling convention MUST be specified explicitly:

```fear
%0 = indcall fast %fn i32 (i32 %arg)
```

The callee value MUST be a valid function pointer for the supplied signature and calling convention. The argument count and argument types MUST match that signature, and the call result MUST have the specified return type.

These constraints SHOULD be checked by the IR verifier.

The textual signature describes the call site's expected function type; it does not declare a module-level function symbol.

### 9.12. Type Cast

```fear
%result = cast %value KIND TYPE
```

Performs an explicit type conversion of the operand.

`KIND` specifies the conversion operation.

`TYPE` specifies the destination type.

`%value` is the value being converted.

The result MUST have the specified destination type.

The following cast kinds are supported:

| Kind | Source type | Destination type | Semantics |
|---|---|---|---|
| `zext` | Integer | Wider integer | Zero extension |
| `sext` | Integer | Wider integer | Sign extension |
| `trunc` | Integer | Narrower integer | Integer truncation |
| `bitcast` | Supported scalar type | Same-size supported scalar type | Bit reinterpretation |
| `sitofp` | Integer | Floating-point | Signed integer to floating-point |
| `uitofp` | Integer | Floating-point | Unsigned integer to floating-point |
| `fptosi` | Floating-point | Integer | Floating-point to signed integer |
| `fptoui` | Floating-point | Integer | Floating-point to unsigned integer |
| `fpromote` | Floating-point | Wider floating-point | Floating-point extension |
| `ftrunc` | Floating-point | Narrower floating-point | Floating-point truncation |
| `inttoptr` | Integer | Pointer | Integer to pointer |
| `ptrtoint` | Pointer | Integer | Pointer to integer |


#### Integer Casts

**`zext` — Zero Extension**

Extends an integer to a wider integer type by filling the newly introduced high-order bits with zeros.

```fear
%0 = cast %1 zext i64
```

The source integer type MUST be narrower than the destination type.

**`sext` — Sign Extension**

Extends an integer to a wider integer type by replicating its sign bit into the newly introduced high-order bits.

```fear
%0 = cast %1 sext i64
```

The source integer type MUST be narrower than the destination type.

**`trunc` — Integer Truncation**

Converts an integer to a narrower integer type by discarding its high-order bits.

```fear
%0 = cast %1 trunc i8
```

The source integer type MUST be wider than the destination type.

The resulting value consists of the lowest-order bits of the source integer.

#### Bitcast

**`bitcast` — Bit Reinterpretation**

Reinterprets the bit representation of a value as another supported type without changing its underlying bits.

```fear
%0 = cast %1 bitcast f32
```

The source and destination types MUST have identical bit widths.

A bitcast MUST NOT perform numerical conversion or change the bit representation.

The set of types supported by `bitcast` is defined by the FEAR IR type system.

#### Integer-to-Floating-Point Casts

**`sitofp` — Signed Integer to Floating-Point**

Converts a signed integer to a floating-point value.

```fear
%0 = cast %1 sitofp f64
```

The source MUST have an integer type and the destination MUST have a floating-point type.

If the source value cannot be represented exactly, the result is rounded according to the active floating-point rounding mode.

**`uitofp` — Unsigned Integer to Floating-Point**

Converts an unsigned integer to a floating-point value.

```fear
%0 = cast %1 uitofp f64
```

The source MUST have an integer type and the destination MUST have a floating-point type.

If the source value cannot be represented exactly, the result is rounded according to the active floating-point rounding mode.

#### Floating-Point-to-Integer Casts

**`fptosi` — Floating-Point to Signed Integer**

Converts a floating-point value to a signed integer.

```fear
%0 = cast %1 fptosi i32
```

The conversion truncates the fractional part toward zero.

The source MUST have a floating-point type and the destination MUST have an integer type.

**`fptoui` — Floating-Point to Unsigned Integer**

Converts a floating-point value to an unsigned integer.

```fear
%0 = cast %1 fptoui i32
```

The conversion truncates the fractional part toward zero.

The source MUST have a floating-point type and the destination MUST have an integer type.

#### Floating-Point Casts

**`fpromote` — Floating-Point Extension**

Converts a floating-point value to a wider floating-point type.

```fear
%0 = cast %1 fpromote f64
```

The source MUST have a narrower floating-point type than the destination.

The conversion preserves the numerical value whenever it is exactly representable in the destination format.

**`ftrunc` — Floating-Point Truncation**

Converts a floating-point value to a narrower floating-point type.

```fear
%0 = cast %1 ftrunc f32
```

The source MUST have a wider floating-point type than the destination.

If the value cannot be represented exactly, the result is rounded according to the active floating-point rounding mode.

#### Pointer Casts

**`inttoptr` — Integer to Pointer**

Converts an integer value to a pointer value.

```fear
%0 = cast %1 inttoptr ptr
```

The source MUST have an integer type and the destination MUST have a pointer type.

The resulting pointer representation and validity are defined by the target data model.

**`ptrtoint` — Pointer to Integer**

Converts a pointer value to an integer value.

```fear
%0 = cast %1 ptrtoint i64
```

The source MUST have a pointer type and the destination MUST have an integer type.

The resulting integer representation is defined by the target data model.

## 9.13. Select

```fear
%result = select TYPE %condition, %true_value, %false_value
```

Selects one of two values based on a boolean condition.

The operands MUST satisfy the following type constraints:

- `%condition` MUST have type `i1`.
- `%true_value` MUST have type `TYPE`.
- `%false_value` MUST have type `TYPE`.
- The result MUST have type `TYPE`.

If `%condition` is `true`, the instruction produces `%true_value`. Otherwise, it produces `%false_value`.

The `TYPE` operand specifies the type of the selected values and the result. It does not specify the type of the condition, which is always `i1`.

Example:

```fear
%0 = select i32 %condition, %a, %b
```

In this example, `%condition` has type `i1`, while `%a`, `%b`, and `%0` have type `i32`.

## 9.14. Global Address

```fear
%result = globaddr @global
```

Produces an address referring to a module-level global symbol.

Example:

```fear
%0 = globaddr @counter
```

The referenced global MUST be resolvable in the module or otherwise supported by the symbol resolution model.

## 9.15. Function Address

```fear
%result = funcaddr @function
```

Produces a pointer referring to a module-level function symbol.

Example:

```fear
%0 = funcaddr @add
```

The result MUST have pointer type (`ptr`).

The referenced function MUST be declared or defined in the module, or otherwise supported by the symbol resolution model.

The instruction does not invoke the function. It only produces its address, which MAY be used as the callee operand of an indirect call.

Example:

```fear
declare @add(i32, i32) -> i32

define @main() -> i32 {
bb0:
  %0 = funcaddr @add
  %1 = iconst i32 10
  %2 = iconst i32 20
  %3 = indcall %0 i32 (i32 %1, i32 %2)
  ret %3
}
```

The function address MUST be compatible with the target's function pointer representation.

The exact representation, relocation and symbol resolution behavior are defined by the target and FEAR backend semantics.

The instruction MUST NOT be used to obtain the address of a global object. Use `globaddr` for global objects.

The referenced function's signature is not encoded in the resulting pointer type. Indirect calls MUST provide their expected signature explicitly.

## 9.16. Unconditional Branch

```fear
br bbTARGET(%arg0, %arg1, ...)
```

Transfers control to the specified basic block.

Example:

```fear
br bb1(%0, %1)
```

The arguments are passed to the target block's parameters.

An empty parameter list is written as:

```fear
br bb1()
```

The target block MUST exist.

The number and types of branch arguments SHOULD match the target block parameters.

## 9.17. Conditional Branch

```fear
condbr %condition, bbTHEN(%then_args...), bbELSE(%else_args...)
```

Example:

```fear
condbr %0, bb1(), bb2()
```

The instruction transfers control to one of two blocks based on the condition.

The first target is selected when the condition is true.

The second target is selected when the condition is false.

Each target has an independent argument list.

Example with block parameters:

```fear
define @choose(i1, i32, i32) -> i32 {
bb0(%0: i1, %1: i32, %2: i32):
  condbr %0, bb1(%1), bb2(%2)

bb1(%3: i32):
  ret %3

bb2(%4: i32):
  ret %4
}
```

## 9.18. Return

### Return without a value

```fear
ret
```

Used by functions returning `void`.

### Return with a value

```fear
ret %value
```

Example:

```fear
ret %0
```

The returned value MUST match the function return type.

A non-void function MUST return a value on every valid return path.

A void function MUST NOT return a value.

These constraints SHOULD be verified after parsing.

## 9.19. Unreachable

```fear
unreachable
```

Marks a point in the control-flow graph that must not be reached during valid execution.

The instruction has no operands and produces no SSA result. It indicates that the current basic block has no valid continuation and that reaching this point represents an invalid or impossible execution path.

Typical uses include:

- A branch that is tracingically impossible after all valid cases have been handled.
- The end of a code path that cannot be reached according to the program's invariants.
- A control-flow path for which no valid successor or return exists.

`unreachable` is a control-flow terminator. It MUST be the final instruction in its basic block and MUST NOT have outgoing control-flow edges.

Unlike `ret`, it does not return to the caller. Unlike `br` and `condbr`, it does not transfer control to another block. Unlike `debugtrap`, it does not request a debugger interruption; it expresses a control-flow fact.

Executing `unreachable` is invalid. The resulting behavior is undefined unless a target execution environment or a more specific FEAR profile defines otherwise. Optimizers MAY use this instruction as an assumption that the corresponding path is not validly executable.

Example:

```fear
define @classify(i32) -> i32 {
bb0(%0: i32):
  %1 = iconst i32 0
  %2 = cmp eq i32 %0, %1
  condbr %2, bb1(), bb2()

bb1:
  ret %1

bb2:
  unreachable
}
```

A verifier SHOULD ensure that `unreachable` appears only as the final instruction of a basic block, in accordance with the general terminator rules.

## 9.20. Debug Trap

```fear
debugtrap
```

Requests a debugger trap at the current point of execution.

The instruction has no operands and produces no SSA result. Its purpose is to provide an explicit debugging breakpoint or trap point in the IR.

The exact mechanism is target- and runtime-dependent. Depending on the execution environment, it may raise a debugger-visible trap, trigger a breakpoint exception, or invoke an equivalent debugging facility. If no debugger is attached, the behavior is determined by the target runtime.

`debugtrap` is an ordinary instruction, not a control-flow terminator. It does not create or remove basic-block successors, and instructions following it remain in the same basic block. Whether execution can resume after the trap depends on the target and debugger.

Example:

```fear
define @main() -> i32 {
bb0:
  %0 = iconst i32 42
  debugtrap
  %1 = add i32 %0, 1
  ret %1
}
```

A conforming parser MUST recognize `debugtrap` as a void instruction. A producer SHOULD emit it only when the target execution environment supports the requested debugging behavior.

---

# 10. Control Flow and Terminators

A basic block contains instructions and ends with a control-flow terminator.

The terminator determines the block's outgoing control-flow edges.

The following instructions are terminators:

- `br`
- `condbr`
- `ret`
- `unreachable`

A terminator MUST be the final instruction of a basic block.

A block MUST NOT contain multiple terminators.

A block MUST NOT contain ordinary instructions after its terminator.

The parser's syntactic acceptance is not a substitute for CFG verification.

A conforming producer MUST emit structurally valid basic blocks.

A conforming consumer SHOULD invoke the FEAR verifier after parsing.

---



# 11. Types

## 11.1. Overview

Types describe the interpretation, representation, and constraints of values in the FEAR IR.

Every value-producing instruction MUST define the type of its result. Function parameters, basic block parameters, global variables, and instruction results are also associated with types.

Types are represented by textual type tokens.

Examples of supported type spellings include:

```fear
void
i1
i8
i16
i32
i64
f32
f64
ptr
```

These examples illustrate common FEAR type spellings and do not necessarily represent the complete set of supported types.

The authoritative set of supported types is defined by the FEAR `Type` implementation.

The following rules apply:

1. A type is parsed using the FEAR type parser.
2. A type is printed using the FEAR type formatter.
3. The printer's output is the canonical spelling for that type.
4. Type aliases MUST NOT be assumed unless explicitly supported by the type parser.
5. Type compatibility is checked by IR semantics and verification.
6. A textual type token alone does not define the complete semantics of a value.

## 11.2. Type Categories

FEAR types are divided into the following conceptual categories.

### 11.2.1. Void Type

The `void` type represents the absence of a value.

It is used to describe functions that do not return a value.

Example:

```fear
define @print(i32) -> void {
bb0(%0: i32):
  ret
}
```

The `void` type MUST NOT be used as the type of an instruction result, function parameter, or basic block parameter unless explicitly permitted by the IR semantics.

A `void` function MUST terminate with a return instruction that does not carry a value.

### 11.2.2. Integer Types

Integer types represent fixed-width integer values.

An integer type is identified by its bit width.

Examples:

```fear
i1
i8
i16
i32
i64
```

An integer type `iN` represents an integer value consisting of exactly `N` bits.

The bit width determines the representable bit patterns:

\[
2^N
\]

Integer values are represented using fixed-width bit patterns.

Signedness is not encoded in the integer type itself. Instead, signedness is determined by the operation interpreting the value.

For example:

- `add` performs integer addition.
- `cmp slt` interprets operands as signed integers.
- `cmp ult` interprets operands as unsigned integers.
- `cast sext` performs sign extension.
- `cast zext` performs zero extension.

Integer arithmetic and conversion behavior MUST follow the semantics defined for the corresponding instruction.

The `i1` type represents a one-bit integer value. It is commonly used for boolean-like results, such as integer comparisons and floating-point comparisons.

Unless otherwise specified, integer types MUST NOT be implicitly converted into other integer types.

### 11.2.3. Floating-Point Types

Floating-point types represent values encoded using floating-point representations.

Examples:

```fear
f32
f64
```

The type determines the floating-point format and its representation width.

For conventional IEEE 754 binary formats:

| Type | Format | Width |
|---|---|---:|
| `f32` | binary32 | 32 bits |
| `f64` | binary64 | 64 bits |

Floating-point values MAY represent:

- Finite positive and negative numbers.
- Positive and negative zero.
- Positive and negative infinity.
- NaN (Not a Number).

Floating-point arithmetic, comparisons, and conversions MUST follow the corresponding FEAR instruction semantics.

Floating-point types are distinct from integer types, even when their representation widths are identical.

For example, `i32` and `f32` are different types and MUST NOT be treated as interchangeable without an explicit conversion.

Unless otherwise specified, floating-point types MUST NOT be implicitly converted into other floating-point types.

### 11.2.4. Pointer Type

The `ptr` type represents a pointer value.

Pointers are used to reference memory locations and are consumed by memory-related instructions, including:

- `alloca`
- `nalloca`
- `load`
- `load.volatile`
- `store`
- `store.volatile`
- `ptroffset`
- `elementptr`
- `globaddr`

The textual `ptr` type does not encode the size of the pointer.

Pointer representation is target-dependent.

The following properties MAY depend on the target architecture and data layout:

- Pointer size.
- Pointer alignment.
- Pointer representation.
- Address space.
- Pointer arithmetic constraints.

A pointer MUST NOT be assumed to have a particular bit width based solely on its textual type spelling.

Pointer operations MUST follow the FEAR memory and pointer semantics.

Unless explicitly supported by the IR, pointers MUST NOT be implicitly converted to integer or floating-point types.

## 11.3. Type Identity

Two types are considered identical when they represent the same FEAR type according to the type system.

Textual spelling alone MUST NOT be used as a substitute for semantic type identity.

For example:

```fear
i32
f32
```

These types have identical representation widths but are not identical types.

Likewise, pointer types and integer types MUST remain distinct regardless of their target-dependent representation sizes.

Type identity is determined by the FEAR `Type` implementation.

## 11.4. Type Compatibility

Type compatibility defines whether values of particular types may be used together in an instruction or operation.

Unless explicitly specified otherwise, FEAR instructions require their operands to have exactly the types prescribed by their respective semantics.

Examples:

- Integer arithmetic requires compatible integer operands.
- Floating-point arithmetic requires compatible floating-point operands.
- Integer comparisons require compatible integer operands.
- Floating-point comparisons require compatible floating-point operands.
- Memory operations require pointer operands where specified.
- Function calls require arguments compatible with the corresponding function parameters.
- Branch arguments MUST match the parameter types of the destination basic block.

Type compatibility MUST be checked by the IR verifier.

Implicit conversions MUST NOT be assumed.

Explicit conversions MUST use the appropriate `cast` instruction.

## 11.5. Type Restrictions

Not every type is valid in every context.

The following restrictions apply unless explicitly overridden by the semantics of an operation:

1. `void` MUST NOT be used where a concrete value is required.
2. Integer operations MUST NOT accept floating-point operands.
3. Floating-point operations MUST NOT accept integer operands.
4. Pointer operations MUST NOT accept non-pointer operands where a pointer is required.
5. Function arguments MUST match the corresponding parameter types.
6. Basic block arguments MUST match the types declared by the destination block.
7. Instruction results MUST have types permitted by the corresponding instruction.
8. Global variables MUST have valid object types.

Violations of these restrictions make the IR invalid.

## 11.6. Target-Dependent Type Properties

Some type properties cannot be determined from the textual type spelling alone.

These properties are determined by the target architecture and, where applicable, the target data layout.

Examples include:

- Pointer size.
- Pointer alignment.
- ABI alignment.
- Memory layout.
- Aggregate layout, if aggregate types are supported.
- Calling convention representation.
- Target-specific restrictions on certain operations.

The same textual IR MAY therefore have different physical representations when compiled for different targets.

Target-dependent properties MUST NOT alter the abstract type identity unless explicitly specified by the FEAR type system.

The target configuration MUST be available to components that require target-dependent type information.

## 11.7. Type Parsing and Canonical Representation

A textual type token is parsed using the FEAR type parser.

The parser MUST reject unsupported or malformed type spellings.

The type formatter produces the canonical textual representation of a type.

For every supported type `T`, the following round-trip property MUST hold:

\[
parse(format(T)) = T
\]

The formatter's output is the authoritative canonical spelling.

Different textual representations MUST NOT be assumed equivalent unless the parser explicitly supports them as aliases.

## 11.8. Type Verification

An IR verifier MUST validate type correctness throughout the module.

At minimum, verification MUST check:

- Validity of all referenced types.
- Validity of instruction result types.
- Operand type compatibility.
- Function parameter and return types.
- Basic block parameter types.
- Branch argument types.
- Function call argument and return types.
- Global variable types.
- Pointer operand requirements.
- Cast source and destination type constraints.
- Restrictions on the use of `void`.

An IR module that violates the type system MUST be rejected by the verifier.

---

# 12. Integer and Floating-Point Literals

## 12.1. Integer Literals

Integer constants support decimal, hexadecimal and character literal representations.

**Decimal notation:**

```fear
0
1
42
-1
+42
```

**Hexadecimal notation:**

```fear
0x0
0xFF
0x1000
-0x10
```

Hexadecimal digits are case-insensitive.

**Character notation:**

```fear
'A'
'0'
'\n'
'\t'
'\x41'
'\\'
'\''
```

Character literals represent a single ASCII character or supported escape sequence.

The character value is converted to an integer before conversion to the destination type.

All integer literal representations specify numeric integer values rather than raw bit patterns.

The parser MUST preserve the literal's mathematical value during parsing and apply destination-type conversion separately.

The implementation SHOULD use an integer parsing representation capable of handling the full supported integer range without unnecessarily restricting unsigned values.

## 12.2. Floating-Point Literals

Floating-point constants support two literal representations.

**Decimal floating-point notation:**

```fear
42.0
-3.14
1.0e10
```

Decimal literals represent numeric floating-point values.

**Integer notation:**

```fear
42
-100
0
```

Integer literals are interpreted as numeric values and converted to the destination floating-point type.

The interpretation of a literal depends on its lexical form:

- Decimal literals represent floating-point numeric values.
- Integer literals represent integer numeric values converted to floating point.

This distinction allows convenient numeric constants while preserving exact representations when required, including signed zero, infinities and NaN payloads.

---

# 13. Parsing Model and Validation

This section describes important behavior of the current reference parser.

It distinguishes syntactic parsing from semantic validation.

## 13.1. Module Parsing

The parser first reads the module header and collects module-level declarations.

Function bodies are stored and parsed after module-level symbols have been collected.

This allows function bodies to refer to functions and globals declared later in the textual file.

## 13.2. Function Body Parsing

The parser uses a two-stage approach for function bodies.

### Stage 1: Block creation

The parser identifies block headers and creates the corresponding basic blocks.

Block parameters are registered during this stage.

This allows branches to refer to blocks that appear later in the textual representation.

### Stage 2: Instruction parsing

Instructions are parsed after the block structure has been created.

This means that forward basic-block references can be resolved.

However, ordinary SSA values are expected to have been defined before they are referenced.

A producer SHOULD emit SSA definitions before their uses.

## 13.3. Entry Block

The first block encountered in a function body is treated as the entry block by the current parser.

The textual block identifier is not sufficient to change this behavior.

Therefore, the first block SHOULD be the intended entry block.

For canonical output, the first block is normally printed as `bb0`.

## 13.4. Block Header Recognition

The current parser recognizes block headers using the `bb` prefix and a trailing colon.

For example:

```fear
bb0:
bb1(%0: i32):
```

Block identifiers SHOULD use the canonical `bb` followed by an integer form.

## 13.5. Instruction Result Binding

A result-producing instruction is canonically written with an assignment:

```fear
%0 = add i32 %1, %2
```

An instruction without a result is written without an assignment:

```fear
ret %0
```

The current parser is permissive in some cases and may accept a result-producing instruction without an explicit result binding.

Such input is not canonical and SHOULD NOT be emitted by producers.

## 13.6. Function Body Termination

A function body ends when the parser encounters a line containing exactly the closing brace token:

```fear
}
```

The closing brace terminates the body.

A producer SHOULD put it on its own line.

## 13.7. Verification

Parsing establishes the structural representation of the module.

It does not guarantee that the resulting IR is semantically valid.

After parsing, consumers SHOULD invoke the FEAR IR verifier.

Verification SHOULD check at least:

- Unique function symbols.
- Unique global symbols.
- Valid function and global references.
- Valid type references.
- Valid SSA definitions.
- No duplicate SSA definitions.
- No invalid SSA uses.
- Correct block parameter types.
- Correct branch argument counts.
- Correct branch argument types.
- Valid entry block.
- Valid terminator placement.
- Valid return types.
- Valid instruction operand types.
- Valid memory operation types.
- Valid function call signatures.
- Valid global initializers.
- Valid alignment and object size.
- Valid control-flow graph structure.

The parser and verifier have different responsibilities.

A successful parse MUST NOT be interpreted as proof of semantic validity.

---

# 14. Canonical Serialization

The canonical textual representation is the output produced by the FEAR module printer.

A canonical serializer SHOULD be deterministic.

Equivalent modules SHOULD produce equivalent output, assuming their semantic structure and symbol identities are equivalent.

## 14.1. Module Ordering

The current printer sorts global and function identifiers before emitting module items.

This makes the output independent of hash-map iteration order.

## 14.2. Block Ordering

The current printer emits blocks in reverse postorder (RPO), followed by any remaining blocks in sorted identifier order.

This ordering is a serialization choice.

It does not alter control-flow semantics.

## 14.3. Instruction Ordering

Instructions are emitted in their basic-block order.

The printer emits the block terminator as part of the block representation.

If the terminator is stored separately from the ordinary instruction list, the printer emits it after the ordinary instructions.

## 14.4. Indentation

Instructions are indented by two spaces relative to the block header.

Example:

```fear
define @main() -> i32 {
bb0:
  %0 = iconst i32 0
  ret %0
}
```



## 14.5. Result Formatting

Instructions that produce a result MUST be printed using the following format:

```fear
%N = instruction ...
```

`%N` represents the textual identifier assigned to the instruction result.

The identifier MUST uniquely identify the result within its function.

The result identifier MUST be followed by a single `=` separator and the instruction representation.

Examples:

```fear
%0 = iconst i32 42
%1 = add %0, %0
%2 = cmp eq %0, %1
%3 = load i64 %ptr
```

Instructions that do not produce a result MUST be printed without a result assignment.

Example:

```fear
store %value, %ptr
br bb1
ret
```

The following rules apply:

1. Every instruction that produces a result MUST have exactly one result assignment.
2. Instructions that do not produce a result MUST NOT have a result assignment.
3. Result identifiers MUST be unique within their function.
4. Result identifiers MUST use the `%N` textual representation, where `N` is a valid value identifier.
5. The result assignment MUST precede the instruction opcode.
6. The result assignment MUST be separated from the opcode by ` = `.
7. The result type is determined by the instruction semantics and MUST NOT be inferred from the textual result identifier.
8. An instruction MUST NOT produce multiple results unless explicitly supported by the FEAR IR.

The textual identifier is a representation of an IR value and does not necessarily correspond to its internal storage identifier.


Instructions without a result are printed without an assignment.

## 14.6. Symbol Formatting

The printer emits an unquoted symbol when the symbol name can be represented using the unquoted symbol syntax.

Otherwise, it emits a quoted symbol.

Examples:

```fear
@main
@.str0
@"name with spaces"
```

## 14.7. String Formatting

Strings are emitted using double quotes.

Special characters are escaped according to Section 3.7.

## 14.8. Default Attributes

The printer may omit default function attributes.

For example, a function with default external linkage and C calling convention may be printed without an attribute list.

This means that textual omission does not necessarily mean the corresponding property is absent.

It means that the property has its default value.

---

# 15. Round-Trip Requirements

The central serialization requirement is that a module can be printed and parsed without changing its meaning.

Let:

- `P(M)` be the textual representation produced by the printer.
- `Q(T)` be the module produced by parsing textual representation `T`.
- `≈` mean semantic equivalence of modules.

The desired round-trip property is:

```fear
Q(P(M)) ≈ M
```

The comparison is semantic rather than textual.

For example, block ordering or omitted default attributes may differ from the original in-memory representation without changing module semantics.

A second desirable property is canonicalization:

```fear
P(Q(P(M))) = P(M)
```

This means that printing a parsed canonical module produces the same canonical text.

## 15.1. Round-Trip Limitations

The current implementation has several areas that SHOULD be addressed before the format is considered stable:

1. Parser and printer escaping rules must remain symmetric.
2. Global initializer size and declared size need explicit verification.
3. Duplicate module symbols should be rejected.
4. Duplicate global attributes should be rejected or assigned explicitly defined semantics.
5. Function argument types should be checked against entry block parameters.
6. All instruction operand types should be verified.
7. Terminator placement should be validated.
8. The parser should reject trailing tokens in all top-level constructs.
9. The parser should reject result assignments for instructions that do not produce values.
10. The parser should reject unbound results from value-producing instructions in strict mode.
11. The type and enum textual representations need to be treated as part of the format contract.

Until these conditions are addressed, the current format should be considered a draft serialization format rather than a fully stable interchange ABI.

---

# 16. Complete Examples

## 16.1. Minimal Function

```fear
module "minimal"

define @main() -> i32 {
bb0:
  %0 = iconst i32 0
  ret %0
}
```

## 16.2. Arithmetic

```fear
module "arithmetic"

define @add(i32, i32) -> i32 {
bb0(%0: i32, %1: i32):
  %2 = add i32 %0, %1
  ret %2
}

define @multiply(i32, i32) -> i32 {
bb0(%0: i32, %1: i32):
  %2 = mul i32 %0, %1
  ret %2
}
```

## 16.3. Conditional Control Flow

```fear
module "conditional"

define @max(i32, i32) -> i32 {
bb0(%0: i32, %1: i32):
  %2 = cmp sgt %0, %1
  condbr %2, bb1(%0), bb2(%1)

bb1(%3: i32):
  ret %3

bb2(%4: i32):
  ret %4
}
```

## 16.4. Loop

```fear
module "loop"

define @sum(i32) -> i32 {
bb0(%0: i32):
  %1 = iconst i32 0
  %2 = iconst i32 0
  br bb1(%1, %2, %0)

bb1(%3: i32, %4: i32, %5: i32):
  %6 = cmp slt %3, %5
  condbr %6, bb2(%3, %4, %5), bb3(%4)

bb2(%7: i32, %8: i32, %9: i32):
  %10 = add i32 %8, %7
  %11 = iconst i32 1
  %12 = add i32 %7, %11
  br bb1(%12, %10, %9)

bb3(%13: i32):
  ret %13
}
```

## 16.5. Memory Operations

```fear
module "memory"

define @load_value(ptr) -> i32 {
bb0(%0: ptr):
  %1 = load i32 %0
  ret %1
}

define @store_value(ptr, i32) -> void {
bb0(%0: ptr, %1: i32):
  store %0, %1
  ret
}
```

## 16.6. Global Variables

```fear
module "globals"

global @counter internal writable align 4 size 4 = bytes [00 00 00 00]

global @message internal align 1 size 6 = cstring "hello"

define @get_counter() -> i32 {
bb0:
  %0 = globaddr @counter
  %1 = load i32 %0
  ret %1
}

define @set_counter(i32) -> void {
bb0(%0: i32):
  %1 = globaddr @counter
  store %1, %0
  ret
}
```

## 16.7. External Functions

```fear
module "external"

declare @puts(ptr) -> i32
declare @abort() -> void

define @main() -> i32 {
bb0:
  %0 = globaddr @message
  %1 = call i32 @puts(%0)
  ret %1
}

global @message internal align 1 size 6 = cstring "hello"
```

## 16.8. Floating-Point Operations

```fear
module "floating"

define @calculate(f64, f64) -> f64 {
bb0(%0: f64, %1: f64):
  %2 = fadd f64 %0, %1
  %3 = fmul f64 %2, %1
  ret %3
}
```

## 16.9. Function Attributes

```fear
module "attributes"

declare @external_function(i32) -> i32 linkage(external) callconv(C)

define @internal_function(i32) -> i32 linkage(internal) callconv(C) {
bb0(%0: i32):
  ret %0
}
```

The exact enum values must be accepted by the corresponding FEAR enum parsers.

---

# 19. Reference Opcode Table

This table summarizes the instruction spellings emitted by the current printer.

| Opcode | Result | Explicit type operand | Terminator |
|---|---:|---:|---:|
| `iconst` | Yes | Yes | No |
| `fconst` | Yes | Yes | No |
| `undef` | Yes | Yes | No |
| `add` | Yes | Yes | No |
| `sub` | Yes | Yes | No |
| `mul` | Yes | Yes | No |
| `sdiv` | Yes | Yes | No |
| `udiv` | Yes | Yes | No |
| `srem` | Yes | Yes | No |
| `urem` | Yes | Yes | No |
| `fadd` | Yes | Yes | No |
| `fsub` | Yes | Yes | No |
| `fmul` | Yes | Yes | No |
| `fdiv` | Yes | Yes | No |
| `frem` | Yes | Yes | No |
| `and` | Yes | Yes | No |
| `or` | Yes | Yes | No |
| `xor` | Yes | Yes | No |
| `shl` | Yes | Yes | No |
| `lshr` | Yes | Yes | No |
| `ashr` | Yes | Yes | No |
| `neg` | Yes | Yes | No |
| `fneg` | Yes | Yes | No |
| `not` | Yes | Yes | No |
| `clz` | Yes | Yes | No |
| `ctz` | Yes | Yes | No |
| `popcnt` | Yes | Yes | No |
| `bswap` | Yes | Yes | No |
| `cmp` | Yes | No | No |
| `fcmp` | Yes | No | No |
| `alloca` | Yes | Yes | No |
| `nalloca` | Yes | Yes | No |
| `load` | Yes | Yes | No |
| `load.volatile` | Yes | Yes | No |
| `store` | No | No | No |
| `store.volatile` | No | No | No |
| `ptroffset` | Yes | No | No |
| `elementptr` | Yes | Yes | No |
| `call` | Depends on return type | Yes | No |
| `indcall` | Depends on return type | Yes | No |
| `cast` | Yes | Yes | No |
| `select` | Yes | Yes | No |
| `globaddr` | Yes | No | No |
| `funcaddr` | Yes | No | No |
| `debugtrap` | No | No | No |
| `br` | No | No | Yes |
| `condbr` | No | No | Yes |
| `ret` | No | No | Yes |
| `unreachable` | No | No | Yes |


The `Result` column describes the canonical representation. A call returning `void` has no result.

---

# 20. Implementation Notes

The following details describe the current implementation and are not necessarily permanent language requirements.

- The lexer tokenizes the input line by line.
- Comments begin with `;`.
- String literals support `\"`, `\\`, `\n`, `\r`, `\t` and `\xNN`.
- Function bodies are parsed after module-level declarations have been collected.
- Basic blocks are created before their instructions are parsed.
- The first encountered block is treated as the entry block.
- Function and global symbol lookup is performed at module scope.
- Block and SSA value identifiers are function-local.
- The printer sorts global and function IDs.
- The printer emits blocks in reverse postorder and then emits remaining blocks.
- Default function attributes may be omitted.
- Type and enum spellings are delegated to the corresponding FEAR implementations.

The parser currently has weaker validation in some areas than the normative requirements in this document.

In particular, producers SHOULD generate canonical output and consumers SHOULD verify the resulting module before using it for optimization or code generation.

---

# 21. Stability Statement

This document describes the intended textual representation and the behavior of the current reference implementation.

The following parts should be considered implementation-defined until explicitly frozen:

- Complete type vocabulary.
- Complete linkage vocabulary.
- Complete calling convention vocabulary.
- Complete integer comparison vocabulary.
- Complete floating-point comparison vocabulary.
- Complete cast vocabulary.
- Exact integer conversion behavior.
- Exact global initializer storage semantics.
- Exact pointer arithmetic semantics.
- Exact memory model semantics.
- Exact variadic call representation and validation.

A future stable release SHOULD freeze these vocabularies and semantics, introduce an explicit format version, and provide conformance tests for parser and printer round-tripping.

---

**End of specification.**
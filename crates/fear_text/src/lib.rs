use fear::prelude::*;
use std::{
    collections::{HashMap, HashSet, hash_map::Entry},
    fmt::{self, Write as _},
    fs::File,
    io::{self, BufReader, BufWriter, Read, Write},
    path::Path,
    str::FromStr,
};

macro_rules! w {
    ($o:expr, $($a:tt)*) => { write!($o, $($a)*).unwrap() };
}

fn make_sig(params: Vec<Type>, ret: Type) -> FunctionSignature {
    FunctionSignature::new(params, ret)
}

#[derive(Debug)]
pub struct ParseError {
    pub line: usize,
    pub msg: String,
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {}: {}", self.line, self.msg)
    }
}

impl std::error::Error for ParseError {}

type R<T> = Result<T, ParseError>;

fn escape(s: &str) -> String {
    let mut o = String::new();
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\n' => o.push_str("\\n"),
            '\r' => o.push_str("\\r"),
            '\t' => o.push_str("\\t"),
            '\0' => o.push_str("\\0"),
            c if (c as u32) < 0x20 => w!(o, "\\x{:02x}", c as u32),
            c => o.push(c),
        }
    }
    o
}

fn parse_ascii_char(s: &str) -> Option<i128> {
    let inner = s.strip_prefix('\'')?.strip_suffix('\'')?;
    let mut chars = inner.chars();

    let c: char = match chars.next()? {
        '\\' => match chars.next()? {
            'n' => '\n',
            'r' => '\r',
            't' => '\t',
            '0' => '\0',
            '\\' => '\\',
            '\'' => '\'',
            'x' => {
                let h1 = chars.next()?;
                let h2 = chars.next()?;
                if !h1.is_ascii_hexdigit() || !h2.is_ascii_hexdigit() {
                    return None;
                }
                let byte = u8::from_str_radix(&format!("{h1}{h2}"), 16).ok()?;
                if !byte.is_ascii() {
                    return None;
                }
                char::from(byte)
            }
            _ => return None,
        },
        c if c.is_ascii() && !matches!(c, '\'' | '\\') => c,
        _ => return None,
    };

    if chars.next().is_some() {
        return None;
    }

    Some(c as u8 as i128)
}

fn sym(name: &str) -> String {
    let plain = !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '$'));
    if plain {
        format!("@{name}")
    } else {
        format!("@\"{}\"", escape(name))
    }
}

struct Names {
    funcs: HashMap<FuncId, String>,
    globals: HashMap<GlobalId, String>,
}

fn vlist(vs: &[ValueId]) -> String {
    vs.iter()
        .map(|v| format!("%{v}"))
        .collect::<Vec<_>>()
        .join(", ")
}

fn vlist_typed(ts: &[Type], vs: &[ValueId]) -> String {
    ts.iter()
        .zip(vs)
        .map(|(t, v)| format!("{} %{v}", t))
        .collect::<Vec<_>>()
        .join(", ")
}

fn target(b: BlockId, args: &[ValueId]) -> String {
    if args.is_empty() {
        format!("bb{b}")
    } else {
        format!("bb{b}({})", vlist(args))
    }
}

fn binop_name(kind: &InstKind) -> Option<&'static str> {
    use InstKind::*;
    Some(match kind {
        Add => "add",
        Sub => "sub",
        Mul => "mul",
        Div { signed: true } => "sdiv",
        Div { signed: false } => "udiv",
        Rem { signed: true } => "srem",
        Rem { signed: false } => "urem",
        FAdd => "fadd",
        FSub => "fsub",
        FMul => "fmul",
        FDiv => "fdiv",
        FRem => "frem",
        And => "and",
        Or => "or",
        Xor => "xor",
        LShl => "shl",
        LShr => "lshr",
        AShr => "ashr",
        _ => return None,
    })
}

fn unop_name(kind: &InstKind) -> Option<&'static str> {
    use InstKind::*;
    Some(match kind {
        Neg => "neg",
        FNeg => "fneg",
        Not => "not",
        Clz => "clz",
        Ctz => "ctz",
        Popcnt => "popcnt",
        BSwap => "bswap",
        _ => return None,
    })
}

fn print_inst(o: &mut String, def: &FunctionDef, names: &Names, inst: &Inst) {
    use InstKind::*;

    let kind = inst.kind();

    w!(o, "  ");

    let res_ty = inst
        .result_value()
        .map(|r| def.type_of(r))
        .unwrap_or(Type::Void);

    if let Some(r) = inst.result_value()
        && r != ValueId::MAX
        && !res_ty.is_void()
    {
        w!(o, "%{r} = ");
    }

    let ops = inst.operands();

    if let Some(n) = binop_name(kind) {
        w!(o, "{n} {res_ty} {}", vlist(ops));
        o.push('\n');
        return;
    }
    if let Some(n) = unop_name(kind) {
        w!(o, "{n} {res_ty} {}", vlist(ops));
        o.push('\n');
        return;
    }

    match kind {
        IConst(v) => w!(o, "iconst {res_ty} {v}"),
        FConst(b) => match res_ty {
            Type::Float32 => {
                w!(o, "fconst {res_ty} {}", f32::from_bits(*b as u32));
            }
            Type::Float64 => {
                w!(o, "fconst {res_ty} {}", f64::from_bits(*b));
            }
            _ => unreachable!(),
        },
        Undef => w!(o, "undef {res_ty}"),
        Cmp(k) => w!(o, "cmp {k} {}", vlist(ops)),
        FCmp(k) => w!(o, "fcmp {k} {}", vlist(ops)),
        Alloca(t) => w!(o, "alloca {t}"),
        NAlloca(t, n) => w!(o, "nalloca {t}, {n}"),
        Load { volatile } => {
            let m = if *volatile { "load.volatile" } else { "load" };
            w!(o, "{m} {res_ty} {}", vlist(ops));
        }
        Store { volatile } => {
            let m = if *volatile { "store.volatile" } else { "store" };
            w!(o, "{m} {}", vlist(ops));
        }
        PtrOffset => w!(o, "ptroffset {}", vlist(ops)),
        ElementPtr(t) => w!(o, "elementptr {t}, {}", vlist(ops)),
        Call(id) => {
            let name = names
                .funcs
                .get(id)
                .cloned()
                .unwrap_or_else(|| format!("@\"#{id}\""));
            w!(o, "call {res_ty} {name}({})", vlist(ops));
        }
        CallIndirect(sig, cc) => {
            if *cc == CallingConvention::default() {
                w!(
                    o,
                    "indcall %{} {} ({})",
                    inst.operand(0).unwrap(),
                    sig.returns,
                    vlist_typed(&sig.params, &inst.operands()[1..]),
                )
            } else {
                w!(
                    o,
                    "indcall {} %{} {} ({})",
                    cc,
                    inst.operand(0).unwrap(),
                    sig.returns,
                    vlist_typed(&sig.params, &inst.operands()[1..]),
                )
            }
        }
        Cast(k) => w!(o, "cast {} {k} {res_ty}", vlist(ops)),
        Select => w!(o, "select {res_ty} {}", vlist(ops)),
        GlobalAddr(g) => {
            let name = names
                .globals
                .get(g)
                .cloned()
                .unwrap_or_else(|| format!("@\"#{g}\""));
            w!(o, "globaddr {name}");
        }
        FuncAddr(f) => {
            let name = names
                .funcs
                .get(f)
                .cloned()
                .unwrap_or_else(|| format!("@\"#{f}\""));
            w!(o, "funcaddr {name}");
        }
        Jump(b) => w!(o, "br {}", target(*b, ops)),
        JumpIf {
            then_block,
            else_block,
        } => {
            let (c, t, e) = def.jumpif_params(inst).expect("jumpif");
            w!(
                o,
                "condbr %{c}, {}, {}",
                target(*then_block, t),
                target(*else_block, e)
            );
        }
        Ret => {
            if ops.is_empty() {
                w!(o, "ret");
            } else {
                w!(o, "ret {}", vlist(ops));
            }
        }
        Unreachable => {
            w!(o, "unreachable");
        }
        DebugTrap => {
            w!(o, "debugtrap");
        }
        _ => unreachable!("binary/unary handled above"),
    }
    o.push('\n');
}

fn print_def(o: &mut String, def: &FunctionDef, names: &Names) {
    let mut order = def.compute_rpo();
    let seen: HashSet<BlockId> = order.iter().copied().collect();
    let mut rest: Vec<BlockId> = def
        .block_ids()
        .into_iter()
        .filter(|b| !seen.contains(b))
        .collect();
    rest.sort();
    order.extend(rest);

    for bid in order {
        let block = def.block(bid).unwrap();

        w!(o, "bb{bid}");
        let params = block.params();
        if !params.is_empty() {
            let ps = params
                .iter()
                .map(|p| format!("%{p}: {}", def.type_of(*p)))
                .collect::<Vec<_>>()
                .join(", ");
            w!(o, "({ps})");
        }
        o.push_str(":\n");

        for inst_id in block.insts() {
            if let Some(inst) = def.inst(*inst_id) {
                print_inst(o, def, names, inst);
            }
        }

        if let Some(t) = *block.terminator() {
            if !block.insts().contains(&t) {
                if let Some(inst) = def.inst(t) {
                    print_inst(o, def, names, inst);
                }
            }
        }
    }
}

pub fn print_module(m: &Module) -> String {
    let mut o = String::new();

    w!(o, "module \"{}\"\n\n", escape(&m.name));

    let names = Names {
        funcs: m
            .functions
            .iter()
            .map(|(id, f)| (*id, sym(&f.name)))
            .collect(),
        globals: m
            .globals
            .iter()
            .map(|(id, g)| (*id, sym(&g.symbol)))
            .collect(),
    };

    let mut gids: Vec<_> = m.globals.keys().copied().collect();
    gids.sort();

    let mut fids: Vec<_> = m.functions.keys().copied().collect();
    fids.sort();

    let mut declarations = Vec::new();
    let mut definitions = Vec::new();

    for id in fids {
        let f = &m.functions[&id];
        let params = f
            .signature
            .params
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join(", ");

        let is_definition = f.definition().is_some();
        let kw = if is_definition { "define" } else { "declare" };

        let mut header = format!("{kw} {}({params}) -> {}", sym(&f.name), f.signature.returns);

        let mut attrs = Vec::new();
        if f.linkage != Linkage::default() {
            attrs.push(format!("linkage({})", f.linkage));
        }
        if f.calling_convention != CallingConvention::default() {
            attrs.push(format!("callconv({})", f.calling_convention));
        }
        if !attrs.is_empty() {
            header.push(' ');
            header.push_str(&attrs.join(" "));
        }

        if let Some(def) = f.definition() {
            definitions.push((header, def));
        } else {
            declarations.push(header);
        }
    }

    let mut has_section = false;

    if !declarations.is_empty() {
        for decl in declarations {
            o.push_str(&decl);
            o.push('\n');
        }
        has_section = true;
    }

    if !gids.is_empty() {
        if has_section {
            o.push('\n');
        }
        for id in gids {
            let g = &m.globals[&id];

            w!(o, "global {} {}", sym(&g.symbol), g.linkage);
            if g.writable {
                w!(o, " writable");
            }
            if g.tls {
                w!(o, " tls");
            }
            w!(o, " align {} size {}", g.align, g.size);

            match &g.initializer {
                None => {}
                Some(GlobalConstant::Zeroinit) => w!(o, " = zeroinit"),
                Some(GlobalConstant::Bytes(bytes)) => {
                    let hex = bytes
                        .iter()
                        .map(|b| format!("{b:02x}"))
                        .collect::<Vec<_>>()
                        .join(" ");
                    w!(o, " = bytes [{hex}]");
                }
                Some(GlobalConstant::CString(s)) => w!(o, " = cstring \"{}\"", escape(s)),
            }

            o.push('\n');
        }
        has_section = true;
    }

    if !definitions.is_empty() {
        if has_section {
            o.push('\n');
        }
        for (i, (header, def)) in definitions.into_iter().enumerate() {
            if i > 0 {
                o.push('\n');
            }
            o.push_str(&header);
            o.push_str(" {\n");
            print_def(&mut o, def, &names);
            o.push_str("}\n");
        }
    }

    o
}

#[derive(Debug, Clone, PartialEq)]
enum Tok {
    Word(String),
    Str(String),
    P(char),
}

fn is_word_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '$' | '%' | '-' | '+' | '#' | '>')
}

fn read_string(it: &mut std::iter::Peekable<std::str::Chars<'_>>, ln: usize) -> R<String> {
    let err = |m: &str| ParseError {
        line: ln,
        msg: m.to_string(),
    };
    let mut bytes: Vec<u8> = Vec::new();
    loop {
        match it.next() {
            None => return Err(err("unterminated string")),
            Some('"') => {
                return String::from_utf8(bytes).map_err(|_| err("invalid UTF-8 in string"));
            }
            Some('\\') => match it.next() {
                Some('n') => bytes.push(b'\n'),
                Some('r') => bytes.push(b'\r'),
                Some('t') => bytes.push(b'\t'),
                Some('0') => bytes.push(b'\0'),
                Some('\'') => bytes.push(b'\''),
                Some('"') => bytes.push(b'"'),
                Some('\\') => bytes.push(b'\\'),
                Some('x') => {
                    let h1 = it.next().ok_or_else(|| err("bad \\x escape"))?;
                    let h2 = it.next().ok_or_else(|| err("bad \\x escape"))?;
                    if !h1.is_ascii_hexdigit() || !h2.is_ascii_hexdigit() {
                        return Err(err("bad \\x escape"));
                    }
                    let v = u8::from_str_radix(&format!("{h1}{h2}"), 16)
                        .map_err(|_| err("bad \\x escape"))?;
                    bytes.push(v);
                }
                _ => return Err(err("bad escape")),
            },
            Some(c) => {
                let mut buf = [0u8; 4];
                bytes.extend_from_slice(c.encode_utf8(&mut buf).as_bytes());
            }
        }
    }
}

fn tokenize(line: &str, ln: usize) -> R<Vec<Tok>> {
    let mut toks = Vec::new();
    let mut it = line.chars().peekable();

    while let Some(&c) = it.peek() {
        if c.is_whitespace() {
            it.next();
        } else if c == ';' {
            break;
        } else if c == '"' {
            it.next();
            toks.push(Tok::Str(read_string(&mut it, ln)?));
        } else if c == '\'' {
            let mut s = String::new();
            s.push(it.next().unwrap());

            let mut closed = false;
            let mut escaped = false;

            for ch in it.by_ref() {
                s.push(ch);
                if escaped {
                    escaped = false;
                } else if ch == '\\' {
                    escaped = true;
                } else if ch == '\'' {
                    closed = true;
                    break;
                }
            }

            if !closed || escaped {
                return Err(ParseError {
                    line: ln,
                    msg: "unterminated character literal".into(),
                });
            }

            if parse_ascii_char(&s).is_none() {
                return Err(ParseError {
                    line: ln,
                    msg: format!("invalid character literal `{s}`"),
                });
            }

            toks.push(Tok::Word(s));
        } else if c == '@' {
            it.next();
            if it.peek() == Some(&'"') {
                it.next();
                let s = read_string(&mut it, ln)?;
                toks.push(Tok::Word(format!("@{s}")));
            } else {
                let mut s = String::from("@");
                while let Some(&c) = it.peek() {
                    if is_word_char(c) {
                        s.push(c);
                        it.next();
                    } else {
                        break;
                    }
                }
                toks.push(Tok::Word(s));
            }
        } else if is_word_char(c) {
            let mut s = String::new();
            while let Some(&c) = it.peek() {
                if is_word_char(c) {
                    s.push(c);
                    it.next();
                } else {
                    break;
                }
            }
            toks.push(Tok::Word(s));
        } else if matches!(c, '(' | ')' | ',' | ':' | '=' | '{' | '}' | '[' | ']') {
            toks.push(Tok::P(c));
            it.next();
        } else {
            return Err(ParseError {
                line: ln,
                msg: format!("unexpected character `{c}`"),
            });
        }
    }

    Ok(toks)
}

struct Cur<'a> {
    t: &'a [Tok],
    p: usize,
    ln: usize,
}

impl<'a> Cur<'a> {
    fn err<T>(&self, m: impl Into<String>) -> R<T> {
        Err(ParseError {
            line: self.ln,
            msg: m.into(),
        })
    }

    fn peek(&self) -> Option<&Tok> {
        self.t.get(self.p)
    }

    fn done(&self) -> bool {
        self.p >= self.t.len()
    }

    fn peek_word(&self) -> Option<&str> {
        match self.peek() {
            Some(Tok::Word(w)) => Some(w),
            _ => None,
        }
    }

    fn word(&mut self) -> R<String> {
        match self.t.get(self.p) {
            Some(Tok::Word(w)) => {
                self.p += 1;
                Ok(w.clone())
            }
            other => self.err(format!("expected word, found {other:?}")),
        }
    }

    fn string(&mut self) -> R<String> {
        match self.t.get(self.p) {
            Some(Tok::Str(s)) => {
                self.p += 1;
                Ok(s.clone())
            }
            other => self.err(format!("expected string, found {other:?}")),
        }
    }

    fn eat(&mut self, c: char) -> bool {
        if self.peek() == Some(&Tok::P(c)) {
            self.p += 1;
            true
        } else {
            false
        }
    }

    fn expect(&mut self, c: char) -> R<()> {
        if self.eat(c) {
            Ok(())
        } else {
            self.err(format!("expected `{c}`, found {:?}", self.peek()))
        }
    }

    fn expect_word(&mut self, w: &str) -> R<()> {
        let got = self.word()?;
        if got == w {
            Ok(())
        } else {
            self.err(format!("expected `{w}`, found `{got}`"))
        }
    }

    fn val<T: FromStr>(&mut self, what: &str) -> R<T> {
        let w = self.word()?;
        match w.parse::<T>() {
            Ok(v) => Ok(v),
            Err(_) => self.err(format!("invalid {what} `{w}`")),
        }
    }

    fn int_impl<T: TryFrom<i128>>(&mut self, w: &str, what: &str) -> R<T> {
        match parse_int(w, true).and_then(|v| T::try_from(v).ok()) {
            Some(v) => Ok(v),
            None => self.err(format!("invalid {what} `{w}`")),
        }
    }

    fn int_or_char_literal_impl<T: TryFrom<i128>>(&mut self, w: &str, what: &str) -> R<T> {
        let val = parse_int(w, true).or_else(|| parse_ascii_char(w));

        match val.and_then(|v| T::try_from(v).ok()) {
            Some(v) => Ok(v),
            None => self.err(format!("invalid {what} '{w}'")),
        }
    }

    fn float32_impl<T: TryFrom<f32>>(&mut self, w: &str, what: &str) -> R<T> {
        let v = w
            .parse::<f32>()
            .ok()
            .or_else(|| parse_int(w, false).map(|v| v as f32));

        match v.and_then(|v| T::try_from(v).ok()) {
            Some(v) => Ok(v),
            None => self.err(format!("invalid {what} `{w}`")),
        }
    }

    fn float64_impl<T: TryFrom<f64>>(&mut self, w: &str, what: &str) -> R<T> {
        let v = w
            .parse::<f64>()
            .ok()
            .or_else(|| parse_int(w, false).map(|v| v as f64));

        match v.and_then(|v| T::try_from(v).ok()) {
            Some(v) => Ok(v),
            None => self.err(format!("invalid {what} `{w}`")),
        }
    }

    fn int<T: TryFrom<i128>>(&mut self, what: &str) -> R<T> {
        let w = self.word()?;
        self.int_impl(&w, what)
    }

    fn int_or_char_literal<T: TryFrom<i128>>(&mut self, what: &str) -> R<T> {
        let w = self.word()?;
        self.int_or_char_literal_impl(&w, what)
    }

    fn float32<T: TryFrom<f32>>(&mut self, what: &str) -> R<T> {
        let w = self.word()?;
        self.float32_impl(&w, what)
    }

    fn float64<T: TryFrom<f64>>(&mut self, what: &str) -> R<T> {
        let w = self.word()?;
        self.float64_impl(&w, what)
    }

    fn symbol(&mut self) -> R<String> {
        let w = self.word()?;
        match w.strip_prefix('@') {
            Some(s) => Ok(s.to_string()),
            None => self.err(format!("expected @symbol, found `{w}`")),
        }
    }
}

fn parse_int(s: &str, allow_hex: bool) -> Option<i128> {
    let (neg, rest) = match s.strip_prefix('-') {
        Some(r) => (true, r),
        None => (false, s.strip_prefix('+').unwrap_or(s)),
    };
    let v = if let Some(b) = rest.strip_prefix("0b") {
        i128::from_str_radix(b, 2).ok()?
    } else if let Some(h) = rest.strip_prefix("0x")
        && allow_hex
    {
        i128::from_str_radix(h, 16).ok()?
    } else {
        rest.parse::<i128>().ok()?
    };
    Some(if neg { -v } else { v })
}

#[derive(Default)]
struct Symbols {
    funcs: HashMap<String, FuncId>,
    globals: HashMap<String, GlobalId>,
}

struct Body {
    func: FuncId,
    retype: Type,
    start: usize,
    end: usize,
}

type Line = (usize, Vec<Tok>);

fn parse_function_attrs(c: &mut Cur) -> R<(Linkage, CallingConvention)> {
    let mut linkage = Linkage::default();
    let mut callconv = CallingConvention::default();

    let mut seen_linkage = false;
    let mut seen_callconv = false;

    while let Some(attr) = c.peek_word() {
        let attr = attr.to_string();
        c.word()?;

        c.expect('(')?;

        match attr.as_str() {
            "linkage" => {
                if seen_linkage {
                    return c.err("duplicate linkage attribute");
                }

                linkage = c.val("linkage")?;
                seen_linkage = true;
            }

            "callconv" => {
                if seen_callconv {
                    return c.err("duplicate callconv attribute");
                }

                callconv = c.val("calling convention")?;
                seen_callconv = true;
            }

            _ => return c.err(format!("unknown function attribute `{attr}`")),
        }

        c.expect(')')?;
    }

    Ok((linkage, callconv))
}

fn tokenize_source(src: &str) -> R<Vec<Line>> {
    let mut lines = Vec::new();

    let mut current = Vec::new();
    let mut current_ln = 0;
    let mut depth = 0i32;

    for (i, line) in src.lines().enumerate() {
        let ln = i + 1;
        let toks = tokenize(line, ln)?;

        if toks.is_empty() {
            continue;
        }

        if current.is_empty() {
            current_ln = ln;
        }

        for tok in toks {
            match tok {
                Tok::P('[') => depth += 1,
                Tok::P(']') => {
                    depth -= 1;

                    if depth < 0 {
                        return Err(ParseError {
                            line: ln,
                            msg: "unexpected `]`".into(),
                        });
                    }
                }

                Tok::P('(') => depth += 1,
                Tok::P(')') => {
                    depth -= 1;

                    if depth < 0 {
                        return Err(ParseError {
                            line: ln,
                            msg: "unexpected `)`".into(),
                        });
                    }
                }
                _ => {}
            }

            current.push(tok);
        }

        if depth == 0 {
            lines.push((current_ln, std::mem::take(&mut current)));
        }
    }

    if depth != 0 {
        return Err(ParseError {
            line: current_ln,
            msg: "unclosed `(`".into(),
        });
    }

    Ok(lines)
}

pub fn parse_module(src: &str) -> R<Module> {
    let lines = tokenize_source(src)?;

    let mut module = Module::new("");
    let mut syms = Symbols::default();
    let mut bodies: Vec<Body> = Vec::new();

    let mut i = 0;
    while i < lines.len() {
        let (ln, toks) = &lines[i];
        let mut c = Cur {
            t: toks,
            p: 0,
            ln: *ln,
        };
        let kw = c.word()?;

        match kw.as_str() {
            "module" => {
                module.name = c.string()?;
                if !c.done() {
                    return c.err(format!("trailing tokens: {:?}", &toks[c.p..]));
                }
            }
            "global" => {
                let (g, name) = parse_global(&mut c)?;
                if !c.done() {
                    return c.err(format!("trailing tokens: {:?}", &toks[c.p..]));
                }
                match syms.globals.entry(name.clone()) {
                    Entry::Occupied(_) => {
                        return c.err(format!("duplicate global symbol `@{name}`"));
                    }
                    Entry::Vacant(entry) => {
                        let id = module.add_global(g);
                        entry.insert(id);
                    }
                }
            }
            "declare" | "define" => {
                let name = c.symbol()?;
                c.expect('(')?;
                let mut params = Vec::new();
                if !c.eat(')') {
                    loop {
                        params.push(c.val::<Type>("type")?);
                        if c.eat(',') {
                            continue;
                        }
                        c.expect(')')?;
                        break;
                    }
                }
                c.expect_word("->")?;
                let retype: Type = c.val("type")?;
                let (linkage, cc) = parse_function_attrs(&mut c)?;

                if kw == "define" {
                    c.expect('{')?;
                    if !c.done() {
                        return c.err(format!("trailing tokens: {:?}", &toks[c.p..]));
                    }
                } else if !c.done() {
                    return c.err(format!("trailing tokens: {:?}", &toks[c.p..]));
                }

                let id = match syms.funcs.entry(name.clone()) {
                    Entry::Occupied(_) => {
                        return c.err(format!("duplicate function symbol `@{name}`"));
                    }
                    Entry::Vacant(entry) => {
                        let id =
                            module.declare_function(&name, make_sig(params, retype), linkage, cc);
                        entry.insert(id);
                        id
                    }
                };

                if kw == "define" {
                    let start = i + 1;
                    let mut j = start;
                    while j < lines.len() && lines[j].1.first() != Some(&Tok::P('}')) {
                        j += 1;
                    }
                    if j >= lines.len() {
                        return c.err("unterminated function body");
                    }
                    if lines[j].1.len() > 1 {
                        return Err(ParseError {
                            line: lines[j].0,
                            msg: format!("trailing tokens: {:?}", &lines[j].1[1..]),
                        });
                    }
                    bodies.push(Body {
                        func: id,
                        retype,
                        start,
                        end: j,
                    });
                    i = j;
                }
            }
            other => return c.err(format!("unexpected `{other}` at top level")),
        }
        i += 1;
    }

    for b in bodies {
        let def = parse_body(&module, b.retype, &lines[b.start..b.end], &syms)?;
        module
            .define_function(b.func, def)
            .map_err(|m| ParseError {
                line: lines[b.start.saturating_sub(1)].0,
                msg: m,
            })?;
    }

    Ok(module)
}

fn parse_global(c: &mut Cur) -> R<(Global, String)> {
    let name = c.symbol()?;
    let mut linkage: Option<Linkage> = None;
    let (mut writable, mut tls) = (false, false);
    let (mut align, mut size) = (1usize, 0usize);
    let (mut seen_writable, mut seen_tls, mut seen_align, mut seen_size) =
        (false, false, false, false);

    while !c.done() && c.peek() != Some(&Tok::P('=')) {
        let w = c.word()?;
        match w.as_str() {
            "writable" => {
                if seen_writable {
                    return c.err("duplicate `writable` attribute");
                }
                seen_writable = true;
                writable = true;
            }
            "tls" => {
                if seen_tls {
                    return c.err("duplicate `tls` attribute");
                }
                seen_tls = true;
                tls = true;
            }
            "align" => {
                if seen_align {
                    return c.err("duplicate `align` attribute");
                }
                seen_align = true;
                align = c.int("align")?;
            }
            "size" => {
                if seen_size {
                    return c.err("duplicate `size` attribute");
                }
                seen_size = true;
                size = c.int("size")?;
            }
            _ => match w.parse::<Linkage>() {
                Ok(l) => {
                    if linkage.is_some() {
                        return c.err("duplicate linkage");
                    }
                    linkage = Some(l);
                }
                Err(_) => return c.err(format!("unknown global attribute `{w}`")),
            },
        }
    }

    let Some(linkage) = linkage else {
        return c.err("global needs linkage");
    };

    let value = if c.eat('=') {
        match c.word()?.as_str() {
            "zeroinit" => Some(GlobalConstant::Zeroinit),
            "bytes" => {
                c.expect('[')?;
                let mut bytes = Vec::new();
                while !c.eat(']') {
                    let h = c.word()?;
                    if h.len() != 2 {
                        return c.err(format!("bad byte `{h}`"));
                    }
                    match u8::from_str_radix(&h, 16) {
                        Ok(b) => bytes.push(b),
                        Err(_) => return c.err(format!("bad byte `{h}`")),
                    }
                }
                Some(GlobalConstant::Bytes(bytes))
            }
            "cstring" => Some(GlobalConstant::CString(c.string()?)),
            other => return c.err(format!("unknown initializer `{other}`")),
        }
    } else {
        None
    };

    Ok((
        Global {
            size,
            align,
            symbol: name.clone(),
            linkage,
            writable,
            tls,
            initializer: value,
        },
        name,
    ))
}

struct Ctx<'a> {
    syms: &'a Symbols,
    vals: HashMap<String, ValueId>,
    blocks: HashMap<String, BlockId>,
    retype: Type,
}

impl Ctx<'_> {
    fn value(
        &self,
        def: &mut FunctionDef,
        blk: BlockId,
        c: &mut Cur,
        expected: Option<Type>,
    ) -> R<ValueId> {
        let first = c.word()?;

        let (annotated_ty, value) = match first.parse::<Type>() {
            Ok(ty) => (Some(ty), c.word()?),
            Err(_) => (None, first),
        };

        let ty = match (annotated_ty, expected) {
            (Some(actual), Some(expected)) if actual != expected => {
                return c.err(format!("expected `{expected}` value, got `{actual}`"));
            }
            (Some(ty), _) | (None, Some(ty)) => ty,
            (None, None) => Type::Void,
        };

        if value == "true" || value == "false" {
            if ty != Type::Int1 {
                return c.err(format!("boolean literal requires i1, got `{ty}`"));
            }

            return Ok(def.make_int_const(blk, Type::Int1, i64::from(value == "true")));
        }

        if value.starts_with('%') {
            let Some(&v) = self.vals.get(&value) else {
                return c.err(format!("undefined value `{value}`"));
            };

            let actual = def.type_of(v);

            if annotated_ty.is_some() || expected.is_some() {
                if actual != ty {
                    return c.err(format!("expected `{ty}` value, got `{actual}`"));
                }
            }

            return Ok(v);
        }

        let ty = if annotated_ty.is_none() && expected.is_none() {
            return c.err(format!("expected a type before constant `{value}`"));
        } else {
            ty
        };

        if ty.is_integer() {
            let v = c.int_or_char_literal_impl::<i128>(&value, "integer")?;

            let v = match v {
                v if ((i64::MIN as i128)..=(i64::MAX as i128)).contains(&v) => v as i64,
                v if v >= 0 && v <= u64::MAX as i128 => v as u64 as i64,
                _ => return c.err("integer constant does not fit in i64 storage"),
            };

            return Ok(def.make_int_const(blk, ty, v));
        }

        match ty {
            Type::Float32 => {
                let v: f32 = c.float32_impl(&value, "float")?;
                Ok(def.make_float_const_from_bits(blk, ty, v.to_bits() as u64))
            }
            Type::Float64 => {
                let v: f64 = c.float64_impl(&value, "float")?;
                Ok(def.make_float_const(blk, ty, v))
            }
            _ => c.err(format!("unsupported constant type `{ty}`")),
        }
    }

    fn value_of(&self, def: &mut FunctionDef, blk: BlockId, c: &mut Cur, ty: Type) -> R<ValueId> {
        self.value(def, blk, c, Some(ty))
    }

    fn block(&self, c: &mut Cur) -> R<BlockId> {
        let w = c.word()?;
        match self.blocks.get(&w) {
            Some(b) => Ok(*b),
            None => c.err(format!("undefined block `{w}`")),
        }
    }

    fn block_args(
        &self,
        def: &mut FunctionDef,
        blk: BlockId,
        to: BlockId,
        c: &mut Cur,
    ) -> R<Vec<ValueId>> {
        c.expect('(')?;

        let params = def.block(to).unwrap().params().clone();
        let mut values = Vec::with_capacity(params.len());

        if c.eat(')') {
            if !params.is_empty() {
                return c.err("incorrect number of block arguments");
            }
            return Ok(values);
        }

        loop {
            let index = values.len();

            let Some(&param) = params.get(index) else {
                return c.err("too many block arguments");
            };

            let ty = def.type_of(param);
            values.push(self.value(def, blk, c, Some(ty))?);

            if c.eat(',') {
                continue;
            }

            c.expect(')')?;
            break;
        }

        if values.len() != params.len() {
            return c.err("incorrect number of block arguments");
        }

        Ok(values)
    }

    fn fn_args(
        &self,
        module: &Module,
        def: &mut FunctionDef,
        blk: BlockId,
        to: FuncId,
        c: &mut Cur,
    ) -> R<Vec<ValueId>> {
        c.expect('(')?;

        let callee = module.function(to).unwrap();
        let ptypes = callee.signature.params.clone();

        let mut values = Vec::with_capacity(ptypes.len());

        if c.eat(')') {
            if !ptypes.is_empty() {
                return c.err("incorrect number of arguments");
            }
            return Ok(values);
        }

        loop {
            let index = values.len();

            let Some(&pty) = ptypes.get(index) else {
                return c.err("too many arguments");
            };

            values.push(self.value(def, blk, c, Some(pty))?);

            if c.eat(',') {
                continue;
            }

            c.expect(')')?;
            break;
        }

        if values.len() != ptypes.len() {
            return c.err("incorrect number of arguments");
        }

        Ok(values)
    }

    fn target(
        &self,
        def: &mut FunctionDef,
        blk: BlockId,
        c: &mut Cur,
    ) -> R<(BlockId, Vec<ValueId>)> {
        let b = self.block(c)?;

        let args = if c.peek() == Some(&Tok::P('(')) {
            self.block_args(def, blk, b, c)?
        } else {
            Vec::new()
        };

        Ok((b, args))
    }
}

fn is_block_header(toks: &[Tok]) -> bool {
    matches!(toks.first(), Some(Tok::Word(w)) if w.starts_with("bb"))
        && toks.last() == Some(&Tok::P(':'))
}

fn parse_body(module: &Module, retype: Type, lines: &[Line], syms: &Symbols) -> R<FunctionDef> {
    let mut def = FunctionDef::new();
    let mut ctx = Ctx {
        syms,
        vals: HashMap::new(),
        blocks: HashMap::new(),
        retype,
    };

    let mut first = true;
    for (ln, toks) in lines.iter().filter(|(_, t)| is_block_header(t)) {
        let mut c = Cur {
            t: toks,
            p: 0,
            ln: *ln,
        };
        let name = c.word()?;

        let bid = if first {
            first = false;
            def.entry()
        } else {
            def.create_block()
        };
        if ctx.blocks.insert(name.clone(), bid).is_some() {
            return c.err(format!("duplicate block `{name}`"));
        }

        if c.eat('(') {
            loop {
                let pname = c.word()?;
                c.expect(':')?;
                let ty: Type = c.val("type")?;
                let v = def.add_block_param(bid, ty);
                ctx.vals.insert(pname, v);
                if c.eat(',') {
                    continue;
                }
                c.expect(')')?;
                break;
            }
        }
        c.expect(':')?;
    }

    if first {
        let ln = lines.first().map(|l| l.0).unwrap_or(0);
        return Err(ParseError {
            line: ln,
            msg: "function body has no blocks".into(),
        });
    }

    let mut cur_block: Option<BlockId> = None;
    for (ln, toks) in lines {
        if is_block_header(toks) {
            let Tok::Word(name) = &toks[0] else {
                unreachable!()
            };
            cur_block = Some(ctx.blocks[name]);
            continue;
        }
        let mut c = Cur {
            t: toks,
            p: 0,
            ln: *ln,
        };
        let Some(blk) = cur_block else {
            return c.err("instruction outside of a block");
        };

        let mut res_name = None;
        if let (Some(Tok::Word(w)), Some(Tok::P('='))) = (toks.first(), toks.get(1)) {
            if w.starts_with('%') {
                res_name = Some(w.clone());
                c.p = 2;
            }
        }

        let v = parse_inst(module, &mut def, blk, &mut c, &ctx)?;

        if !c.done() {
            return c.err(format!("trailing tokens: {:?}", &toks[c.p..]));
        }

        if let Some(name) = res_name {
            if v == ValueId::MAX {
                return c.err("instruction does not produce a value");
            }
            if ctx.vals.insert(name.clone(), v).is_some() {
                return c.err(format!("value `{name}` defined twice"));
            }
        }
    }

    Ok(def)
}

#[allow(unused_macros)]
fn parse_inst(
    module: &Module,
    def: &mut FunctionDef,
    blk: BlockId,
    c: &mut Cur,
    ctx: &Ctx,
) -> R<ValueId> {
    let m = c.word()?;

    macro_rules! binop_checked {
        ($def:expr, $blk:expr, $c:expr, $f:ident, $check:ident, $checkname:expr) => {{
            let ty: Type = c.val("type")?;
            if !ty.$check() {
                return $c.err(format!("expected {} type", $checkname));
            }
            let a = ctx.value_of($def, $blk, $c, ty)?;
            c.expect(',')?;
            let b = ctx.value_of($def, $blk, $c, ty)?;
            def.$f(blk, ty, a, b)
        }};
        ($def:expr, $blk:expr, $c:expr, $f:ident, $signed:expr, $check:ident, $checkname:expr) => {{
            let ty: Type = c.val("type")?;
            if !ty.$check() {
                return $c.err(format!("expected {} type", $checkname));
            }
            let a = ctx.value_of($def, $blk, $c, ty)?;
            c.expect(',')?;
            let b = ctx.value_of($def, $blk, $c, ty)?;
            def.$f(blk, $signed, ty, a, b)
        }};
    }

    macro_rules! unop_checked {
        ($def:expr, $blk:expr, $c:expr, $f:ident, $check:ident, $checkname:expr) => {{
            let ty: Type = c.val("type")?;
            if !ty.$check() {
                return $c.err(format!("expected {} type", $checkname));
            }
            let a = ctx.value_of($def, $blk, $c, ty)?;
            def.$f(blk, ty, a)
        }};
        ($c:expr, $f:ident, $signed:expr, $check:ident, $checkname:expr) => {{
            let ty: Type = c.val("type")?;
            if !ty.$check() {
                return $c.err(format!("expected {} type", $checkname));
            }
            let a = ctx.value($def, $blk, $c)?;
            def.$f(blk, $signed, ty, a)
        }};
    }

    let v = match m.as_str() {
        "iconst" => {
            let ty: Type = c.val("type")?;
            let v: i128 = c.int_or_char_literal("integer")?;
            let v = match v {
                v if ((i64::MIN as i128)..=(i64::MAX as i128)).contains(&v) => v as i64,
                v if v >= 0 && v <= u64::MAX as i128 => v as u64 as i64,
                _ => return c.err("integer constant does not fit in i64 storage"),
            };
            def.make_int_const(blk, ty, v)
        }
        "fconst" => {
            let ty: Type = c.val("type")?;

            match ty {
                Type::Float32 => {
                    let v: f32 = c.float32("float")?;
                    def.make_float_const_from_bits(blk, ty, v.to_bits() as u64)
                }
                Type::Float64 => {
                    let v: f64 = c.float64("float")?;
                    def.make_float_const(blk, ty, v)
                }
                _ => return c.err(format!("expected float type for `fconst`, found `{ty}`")),
            }
        }
        "undef" => {
            let ty: Type = c.val("type")?;
            def.make_undef(blk, ty)
        }

        "add" => binop_checked!(def, blk, c, make_int_add, is_integer, "integer"),
        "sub" => binop_checked!(def, blk, c, make_int_sub, is_integer, "integer"),
        "mul" => binop_checked!(def, blk, c, make_int_mul, is_integer, "integer"),
        "sdiv" => binop_checked!(def, blk, c, make_int_div, true, is_integer, "integer"),
        "udiv" => binop_checked!(def, blk, c, make_int_div, false, is_integer, "integer"),
        "srem" => binop_checked!(def, blk, c, make_int_rem, true, is_integer, "integer"),
        "urem" => binop_checked!(def, blk, c, make_int_rem, false, is_integer, "integer"),
        "neg" => unop_checked!(def, blk, c, make_int_neg, is_integer, "integer"),
        "clz" => unop_checked!(def, blk, c, make_clz, is_integer, "integer"),
        "ctz" => unop_checked!(def, blk, c, make_ctz, is_integer, "integer"),
        "popcnt" => unop_checked!(def, blk, c, make_popcnt, is_integer, "integer"),
        "bswap" => unop_checked!(def, blk, c, make_bswap, is_integer, "integer"),

        "fadd" => binop_checked!(def, blk, c, make_float_add, is_float, "float"),
        "fsub" => binop_checked!(def, blk, c, make_float_sub, is_float, "float"),
        "fmul" => binop_checked!(def, blk, c, make_float_mul, is_float, "float"),
        "fdiv" => binop_checked!(def, blk, c, make_float_div, is_float, "float"),
        "frem" => binop_checked!(def, blk, c, make_float_rem, is_float, "float"),
        "fneg" => unop_checked!(def, blk, c, make_float_neg, is_float, "float"),

        "and" => binop_checked!(def, blk, c, make_bitand, is_integer, "integer"),
        "or" => binop_checked!(def, blk, c, make_bitor, is_integer, "integer"),
        "xor" => binop_checked!(def, blk, c, make_bitxor, is_integer, "integer"),
        "not" => unop_checked!(def, blk, c, make_bitnot, is_integer, "integer"),
        "shl" => binop_checked!(def, blk, c, make_lshl, is_integer, "integer"),
        "lshr" => binop_checked!(def, blk, c, make_lshr, is_integer, "integer"),
        "ashr" => binop_checked!(def, blk, c, make_ashr, is_integer, "integer"),

        "cmp" => {
            let k: IntCmp = c.val("integer predicate")?;
            let a = ctx.value(def, blk, c, None)?;
            let ty = def.type_of(a);
            c.expect(',')?;
            let b = ctx.value_of(def, blk, c, ty)?;
            def.make_int_cmp(blk, k, a, b)
        }
        "fcmp" => {
            let k: FloatCmp = c.val("float predicate")?;
            let a = ctx.value(def, blk, c, None)?;
            let ty = def.type_of(a);
            c.expect(',')?;
            let b = ctx.value_of(def, blk, c, ty)?;
            def.make_float_cmp(blk, k, a, b)
        }
        "alloca" => {
            let ty: Type = c.val("type")?;
            def.make_alloca(blk, ty)
        }
        "nalloca" => {
            let ty: Type = c.val("type")?;
            c.expect(',')?;
            let n: usize = c.int("count")?;
            def.make_nalloca(blk, ty, n)
        }
        "load" | "load.volatile" => {
            let ty: Type = c.val("type")?;
            let p = ctx.value_of(def, blk, c, Type::Pointer)?;
            def.make_load(blk, m == "load.volatile", ty, p)
        }
        "store" | "store.volatile" => {
            let p = ctx.value_of(def, blk, c, Type::Pointer)?;
            c.expect(',')?;
            let v = ctx.value(def, blk, c, None)?;
            def.make_store(blk, m == "store.volatile", p, v);
            ValueId::MAX
        }
        "ptroffset" => {
            let b = ctx.value_of(def, blk, c, Type::Pointer)?;
            c.expect(',')?;
            let o = ctx.value(def, blk, c, None)?;
            def.make_ptr_offset(blk, b, o)
        }
        "elementptr" => {
            let ty: Type = c.val("type")?;
            c.expect(',')?;
            let b = ctx.value_of(def, blk, c, Type::Pointer)?;
            c.expect(',')?;
            let o = ctx.value(def, blk, c, None)?;
            def.make_element_ptr(blk, ty, b, o)
        }
        "cast" => {
            let v = ctx.value(def, blk, c, None)?;
            let k: CastKind = c.val("cast kind")?;
            let ty: Type = c.val("type")?;
            def.make_cast(blk, k, ty, v)
        }
        "select" => {
            let ty: Type = c.val("type")?;
            let cond = ctx.value_of(def, blk, c, Type::Int1)?;
            c.expect(',')?;
            let a = ctx.value_of(def, blk, c, ty)?;
            c.expect(',')?;
            let b = ctx.value_of(def, blk, c, ty)?;
            def.make_select(blk, ty, cond, a, b)
        }
        "globaddr" => {
            let name = c.symbol()?;
            let Some(&g) = ctx.syms.globals.get(&name) else {
                return c.err(format!("unknown global `@{name}`"));
            };
            def.make_global_addr(blk, g)
        }
        "funcaddr" => {
            let name = c.symbol()?;
            let Some(&f) = ctx.syms.funcs.get(&name) else {
                return c.err(format!("unknown function  `@{name}`"));
            };
            def.make_func_addr(blk, f)
        }
        "call" => {
            let ty: Type = c.val("type")?;
            let name = c.symbol()?;
            let Some(&f) = ctx.syms.funcs.get(&name) else {
                return c.err(format!("unknown function `@{name}`"));
            };
            let args = ctx.fn_args(module, def, blk, f, c)?;
            def.make_call(blk, ty, f, &args)
        }
        "indcall" => {
            let cc = match c.peek_word() {
                Some(w) if w.parse::<CallingConvention>().is_ok() => c.val("calling convention")?,
                _ => CallingConvention::default(),
            };

            let callee = ctx.value_of(def, blk, c, Type::Pointer)?;

            let ret: Type = c.val("return type")?;

            c.expect('(')?;

            let mut params = Vec::new();
            let mut args = Vec::new();

            if !c.eat(')') {
                loop {
                    let ty: Type = c.val("argument type")?;
                    let arg = ctx.value_of(def, blk, c, ty)?;

                    params.push(ty);
                    args.push(arg);

                    if c.eat(',') {
                        continue;
                    }

                    c.expect(')')?;
                    break;
                }
            }

            let sig = FunctionSignature::new(params, ret);

            def.make_indirect_call(blk, sig, cc, callee, &args)
        }
        "br" => {
            let (t, args) = ctx.target(def, blk, c)?;
            def.make_jump(blk, t, args);
            ValueId::MAX
        }
        "condbr" => {
            let cond = ctx.value_of(def, blk, c, Type::Int1)?;
            c.expect(',')?;
            let (tb, ta) = ctx.target(def, blk, c)?;
            c.expect(',')?;
            let (eb, ea) = ctx.target(def, blk, c)?;
            def.make_jumpif(blk, cond, tb, ta, eb, ea);
            ValueId::MAX
        }
        "ret" => {
            let v = if ctx.retype.is_void() {
                if !c.done() {
                    return c.err("void function cannot return a value");
                }
                None
            } else {
                if c.done() {
                    return c.err(format!("expected return value of type `{}`", ctx.retype));
                }
                Some(ctx.value_of(def, blk, c, ctx.retype)?)
            };
            def.make_ret(blk, v);
            ValueId::MAX
        }
        "unreachable" => {
            def.make_unreachable(blk);
            ValueId::MAX
        }
        "debugtrap" => {
            def.make_debugtrap(blk);
            ValueId::MAX
        }

        other => return c.err(format!("unknown instruction `{other}`")),
    };

    Ok(v)
}

/// Writes a module in FEAR textual IR format.
pub fn write<W: Write>(value: &Module, mut writer: W) -> io::Result<()> {
    let text = print_module(value);
    writer.write_all(text.as_bytes())
}

/// Reads a module from FEAR textual IR format.
pub fn read<R: Read>(mut reader: R) -> io::Result<Module> {
    let mut src = String::new();
    reader.read_to_string(&mut src)?;

    parse_module(&src).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
}

pub fn write_to_file(value: &Module, path: &Path) -> io::Result<()> {
    let file = File::create(path)?;
    let writer = BufWriter::new(file);
    write(value, writer)
}

pub fn load_from_file(path: &Path) -> io::Result<Module> {
    let file = File::open(path)?;
    let reader = BufReader::new(file);
    read(reader)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_loop() {
        let src = r#"
module "t"

declare @helper(i64) -> i64 linkage(default) callconv(default)
declare @voidhelper() -> void

define @f(i64) -> i64 linkage(default) callconv(default) {
bb0(%0: i64):
  %1 = iconst i64 0
  br bb1(%1)
bb1(%2: i64):
  %3 = cmp slt %2, %0
  condbr %3, bb2(%2), bb3(%2)
bb2(%4: i64):
  %5 = call i64 @helper(%4)
  call void @voidhelper()
  br bb1(%5)
bb3(%6: i64):
  ret %6
}
"#;
        let m = parse_module(src).unwrap();
        println!("{}", print_module(&m));
        m.verify().unwrap();
    }

    #[test]
    fn value_names() {
        let src = r#"
module "t"

define @test(i64) -> i64 {
bb0(%arg: i64):
    %zero = iconst i64 0
    %sum = add i64 %arg, %zero
    ret %sum
}
"#;
        let m = parse_module(src).unwrap();
        println!("{}", print_module(&m));
        m.verify().unwrap();
    }

    #[test]
    fn puts_hello_world() {
        let src = r#"
module "hello_world"

declare @puts(ptr) -> i32

global @.message internal align 1 size 14 = cstring "Hello, world!"

define @main() -> i32 {
bb0:
  %0 = globaddr @.message
  %1 = call i32 @puts(%0)
  %2 = iconst i32 0
  ret %2
}
"#;
        let m = parse_module(src).unwrap();
        // println!("{}", print_module(&m));
        println!("{}", m.dump());
        m.verify().unwrap();
    }

    #[test]
    fn rejects_integer_constant_outside_i64_storage() {
        let src = r#"
module "t"
define @test() -> i32 {
bb0:
  %x = iconst i32 170141183460469231731687303715884105728
  ret %x
}
"#;
        assert!(parse_module(src).is_err());
    }
}

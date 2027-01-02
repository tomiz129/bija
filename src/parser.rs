use crate::lexer::{Line, Token, lex};
use crate::{Op, Pos, Result, Type};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Pass {
    Read,
    Mut,
    Own,
    OwnMut,
}

pub(crate) struct Param<'s> {
    pub name: Token<'s>,
    pub ty: Type,
    pub pass: Pass,
    pub default: Option<Expr<'s>>,
}
pub(crate) struct Arg<'s> {
    pub piped: bool,
    pub name: Option<Token<'s>>,
    pub expr: Expr<'s>,
}
use std::collections::HashMap;
mod generics;
mod interfaces;
pub(crate) use generics::{Factory, Target};
mod types;
pub(crate) use types::{Alias, Instance, Types};
pub(crate) struct Global<'s> {
    pub name: Token<'s>,
    pub annotation: Option<Type>,
    pub value: Expr<'s>,
}
pub(crate) struct Module<'s> {
    pub interface_names: Vec<Token<'s>>,
    pub factory: Option<Factory<'s>>,
    pub aliases: Vec<(Token<'s>, Alias)>,
    pub constants: Vec<Global<'s>>,
    pub functions: Vec<Function<'s>>,
    pub structs: Vec<Struct<'s>>,
}
pub(crate) struct Struct<'s> {
    pub instance: Option<Instance>,
    pub public_fields: Option<Vec<&'s str>>,
    pub name: Token<'s>,
    pub generated: Option<String>,
    pub fields: Vec<Param<'s>>,
    pub variants: Vec<(Token<'s>, Vec<Param<'s>>)>,
}
pub(crate) struct Function<'s> {
    pub named_only: bool,
    pub restricted: bool,
    pub name: Token<'s>,
    pub owner: Option<&'s str>,
    pub specialization: Vec<Type>,
    pub public: bool,
    pub origins: Vec<Token<'s>>,
    pub params: Vec<Param<'s>>,
    pub result: Type,
    pub body: Vec<Stmt<'s>>,
}
pub(crate) struct Expr<'s> {
    pub at: Pos,
    pub kind: Kind<'s>,
}
mod strings;
pub(crate) enum Kind<'s> {
    Unit,
    Cast(Box<Expr<'s>>, Type),
    Try(Box<Expr<'s>>),
    Sequence(Vec<Expr<'s>>),
    Entry(Box<Expr<'s>>, Box<Expr<'s>>),
    Tuple(Vec<Expr<'s>>),
    Index(Box<Expr<'s>>, Box<Expr<'s>>),
    Text(String),
    Char(char),
    Interpolate(Vec<Expr<'s>>),
    Number(&'s str),
    Bool(bool),
    Name(&'s str),
    Field(Box<Expr<'s>>, Token<'s>),
    Mark(Pass, Box<Expr<'s>>),
    Imported(&'s str, Token<'s>, Vec<Type>, Vec<Arg<'s>>),
    Method(Box<Expr<'s>>, Token<'s>, Vec<Arg<'s>>),
    New(usize, Vec<Arg<'s>>),
    Generic(&'s str, Vec<Type>, Vec<Arg<'s>>),
    Call(&'s str, Vec<Arg<'s>>),
    Not(Box<Expr<'s>>),
    Invert(Box<Expr<'s>>),
    Neg(Box<Expr<'s>>),
    Conditional(Box<Expr<'s>>, Box<Expr<'s>>, Box<Expr<'s>>),
    Binary(Op, Box<Expr<'s>>, Box<Expr<'s>>),
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Mode {
    Let,
    Var,
    LoopIndex,
    Param,
    MutableParam,
    OwnedParam,
}
pub(crate) struct WhenArm<'s> {
    pub patterns: Vec<(Expr<'s>, Option<Expr<'s>>)>,
    pub condition: Option<Expr<'s>>,
    pub body: Vec<Stmt<'s>>,
}
pub(crate) enum Stmt<'s> {
    Unsafe(Token<'s>, String, Vec<Stmt<'s>>),
    Each(Token<'s>, Expr<'s>, Vec<Stmt<'s>>),
    SetItem(
        Token<'s>,
        Expr<'s>,
        Vec<Token<'s>>,
        Option<(Op, Pos)>,
        Expr<'s>,
    ),
    LoopControl(Pos, bool),
    Range(Token<'s>, Vec<Arg<'s>>, Vec<Stmt<'s>>),
    When(Vec<WhenArm<'s>>),
    Match(Expr<'s>, Vec<WhenArm<'s>>),
    Slice(Token<'s>, Token<'s>, bool, Vec<Arg<'s>>),
    Unpack(Mode, Vec<Token<'s>>, Expr<'s>),
    Declare(Mode, Token<'s>, Option<Type>, Option<Expr<'s>>),
    Assign(Token<'s>, Vec<Token<'s>>, Expr<'s>),
    Branch {
        at: Pos,
        repeat: bool,
        condition: Expr<'s>,
        body: Vec<Stmt<'s>>,
    },
    Defer(Expr<'s>),
    Return(Pos, Option<Expr<'s>>),
    Expr(Expr<'s>),
}

struct Cursor<'a, 's> {
    types: &'a Types,
    tokens: std::vec::IntoIter<Token<'s>>,
    end: Token<'s>,
    binary_ops: usize,
}
impl<'a, 's> Cursor<'a, 's> {
    fn new(mut line: Line<'s>, types: &'a Types) -> Self {
        let end = line.tokens.pop().unwrap();
        Self {
            types,
            tokens: line.tokens.into_iter(),
            end,
            binary_ops: 0,
        }
    }
    fn peek(&self) -> Token<'s> {
        self.tokens.as_slice().first().copied().unwrap_or(self.end)
    }
    fn take(&mut self) -> Result<Token<'s>> {
        self.tokens
            .next()
            .ok_or_else(|| self.end.pos.error("E_SYNTAX", "式 が必要です"))
    }
    fn expect(&mut self, text: &str) -> Result<()> {
        if self.peek().text != text {
            return Err(self
                .peek()
                .pos
                .error("E_SYNTAX", format!("{text} が必要です")));
        }
        self.take()?;
        Ok(())
    }
    fn finish(&self) -> Result<()> {
        if self.tokens.len() == 0 {
            Ok(())
        } else {
            Err(self.peek().pos.error("E_SYNTAX", "余分な記述があります"))
        }
    }
    fn name(&mut self) -> Result<Token<'s>> {
        let t = self.take()?;
        if t.text.is_empty() || !matches!(t.text.as_bytes()[0],b'a'..=b'z'|b'A'..=b'Z'|b'_') {
            return Err(t.pos.error("E_NAME", "名前は英字または _ で始めてください"));
        }
        if matches!(
            t.text,
            "struct"
                | "interface"
                | "pub"
                | "import"
                | "from"
                | "Some"
                | "None"
                | "Ok"
                | "Err"
                | "Array"
                | "List"
                | "Box"
                | "AllocError"
                | "Option"
                | "Result"
                | "try"
                | "enum"
                | "unsafe"
                | "fn"
                | "defer"
                | "return"
                | "let"
                | "var"
                | "const"
                | "if"
                | "default"
                | "when"
                | "match"
                | "break"
                | "continue"
                | "for"
                | "in"
                | "alias"
                | "as"
                | "and"
                | "or"
                | "not"
                | "true"
                | "false"
                | "Int"
                | "UInt"
                | "I64"
                | "I8"
                | "I16"
                | "I32"
                | "U16"
                | "U32"
                | "U64"
                | "Bool"
                | "String"
                | "Char"
                | "Byte"
                | "U8"
                | "Unit"
        ) {
            let hint = if t.text == "default" {
                "default は when と match の末尾の分岐に使います。名前には fallback などを使ってください".to_owned()
            } else {
                format!(
                    "{} は名前に使えません。例えば {}_value に変更してください",
                    t.text, t.text
                )
            };
            return Err(t.pos.error("E_RESERVED", hint));
        }
        Ok(t)
    }
    // Contextual so existing identifiers such as `named` remain valid.
    fn named_only(&mut self) -> Result<bool> {
        if self.peek().text != "named" {
            return Ok(false);
        }
        self.take()?;
        Ok(true)
    }
    fn group<T>(&mut self, mut read: impl FnMut(&mut Self) -> Result<T>) -> Result<Vec<T>> {
        self.expect("(")?;
        let mut values = vec![];
        if self.peek().text == "\n" {
            self.take()?;
            while self.peek().text != ")" {
                values.push(read(self)?);
                if self.peek().text != "\n" {
                    return Err(self.peek().pos.error(
                        "E_SYNTAX",
                        "複数行ではカンマを使わず要素ごとに改行してください",
                    ));
                }
                self.take()?;
            }
            self.expect(")")?;
            return Ok(values);
        }
        if self.peek().text != ")" {
            loop {
                values.push(read(self)?);
                if self.peek().text != "," {
                    break;
                }
                self.take()?;
                if self.peek().text == ")" {
                    return Err(self
                        .peek()
                        .pos
                        .error("E_SYNTAX", "末尾のカンマを削除してください"));
                }
            }
        }
        self.expect(")")?;
        Ok(values)
    }
    fn marker(&mut self) -> Result<Pass> {
        let pass = match self.peek().text {
            "!" => Pass::Mut,
            "#" => Pass::Own,
            _ => return Ok(Pass::Read),
        };
        self.take()?;
        Ok(pass)
    }
    fn is_slice(&self) -> bool {
        self.peek().text == "Slice" && self.tokens.as_slice().get(1).is_some_and(|t| t.text == "{")
    }
    fn slice_type(&mut self) -> Result<Type> {
        let at = self.peek().pos;
        self.expect("Slice")?;
        self.expect("{")?;
        let item = crate::Element::from_type(self.type_name()?, at)?;
        self.expect("}")?;
        let mutable = match self.peek().text {
            "!" => true,
            "&" => false,
            _ => return Err(at.error("E_SLICE", "Slice{T}& または Slice{T}! を指定してください")),
        };
        self.take()?;
        Ok(Type::Slice(item, mutable))
    }
    fn param(&mut self, field: bool) -> Result<Param<'s>> {
        let mutable = !field && self.peek().text == "var";
        if mutable {
            self.take()?;
        }
        let name = self.name()?;
        let (ty, mut pass) = if !field && self.is_slice() {
            let ty = self.slice_type()?;
            (
                ty,
                if matches!(ty, Type::Slice(_, true)) {
                    Pass::Mut
                } else {
                    Pass::Read
                },
            )
        } else {
            (
                self.type_name()?,
                if field { Pass::Own } else { self.marker()? },
            )
        };
        if mutable {
            if pass != Pass::Own {
                return Err(name
                    .pos
                    .error("E_PARAM", "var は所有権を受け取る 型# にだけ使えます"));
            }
            pass = Pass::OwnMut;
        }
        let default = if self.peek().text == "=" {
            self.take()?;
            Some(self.expr(1, 0)?)
        } else {
            None
        };
        Ok(Param {
            name,
            ty,
            default,
            pass,
        })
    }
    fn argument(&mut self, depth: usize) -> Result<Arg<'s>> {
        let name = if self.tokens.as_slice().get(1).is_some_and(|t| t.text == "=") {
            let name = self.name()?;
            self.expect("=")?;
            Some(name)
        } else {
            None
        };
        Ok(Arg {
            piped: false,
            name,
            expr: self.expr(1, depth)?,
        })
    }
    fn expr(&mut self, min: u8, depth: usize) -> Result<Expr<'s>> {
        let t = self.peek();
        if depth > 32 {
            return Err(t
                .pos
                .error("E_SYNTAX", "式の入れ子が試作版の上限を超えました"));
        }
        if matches!(t.text, "!" | "#" | "&") {
            return Err(t
                .pos
                .error("E_SYNTAX", "借用・移動の記号は対象の後ろに書いてください"));
        }
        let mut left = match t.text {
            "[" => {
                self.take()?;
                let mut items = vec![];
                let multiline = self.peek().text == "\n";
                if multiline {
                    self.take()?;
                }
                while self.peek().text != "]" {
                    let mut item = self.expr(1, depth + 1)?;
                    if self.peek().text == "=" {
                        let at = self.take()?.pos;
                        let value = self.expr(1, depth + 1)?;
                        item = Expr {
                            at,
                            kind: Kind::Entry(Box::new(item), Box::new(value)),
                        };
                    }
                    items.push(item);
                    if multiline {
                        self.expect("\n")?;
                    } else {
                        if self.peek().text != "," {
                            break;
                        }
                        self.take()?;
                        if self.peek().text == "]" {
                            return Err(self
                                .peek()
                                .pos
                                .error("E_SYNTAX", "末尾にカンマは付けません"));
                        }
                    }
                }
                self.expect("]")?;
                Expr {
                    at: t.pos,
                    kind: Kind::Sequence(items),
                }
            }
            "try" => {
                self.take()?;
                Expr {
                    at: t.pos,
                    kind: Kind::Try(Box::new(self.expr(10, depth + 1)?)),
                }
            }
            "(" if self.tokens.as_slice().get(1).is_some_and(|v| v.text == ")") => {
                self.take()?;
                self.take()?;
                Expr {
                    at: t.pos,
                    kind: Kind::Unit,
                }
            }
            "(" => {
                self.take()?;
                let e = self.expr(1, depth + 1)?;
                if self.peek().text == "," {
                    let mut parts = vec![e];
                    while self.peek().text == "," {
                        self.take()?;
                        parts.push(self.expr(1, depth + 1)?);
                    }
                    self.expect(")")?;
                    Expr {
                        at: t.pos,
                        kind: Kind::Tuple(parts),
                    }
                } else {
                    self.expect(")")?;
                    e
                }
            }
            "-" => {
                self.take()?;
                Expr {
                    at: t.pos,
                    kind: Kind::Neg(Box::new(self.expr(10, depth + 1)?)),
                }
            }
            "not" | "~" => {
                self.take()?;
                let child = Box::new(self.expr(if t.text == "not" { 2 } else { 10 }, depth + 1)?);
                Expr {
                    at: t.pos,
                    kind: if t.text == "not" {
                        Kind::Not(child)
                    } else {
                        Kind::Invert(child)
                    },
                }
            }
            "true" | "false" => {
                self.take()?;
                Expr {
                    at: t.pos,
                    kind: Kind::Bool(t.text == "true"),
                }
            }
            word if word.starts_with(['"', '`', '\'']) => {
                self.take()?;
                self.string(t, depth)?
            }
            "String" => {
                self.take()?;
                Expr {
                    at: t.pos,
                    kind: Kind::Call("String", self.group(|c| c.argument(depth + 1))?),
                }
            }
            word if word.starts_with(|c: char| c.is_ascii_digit()) => {
                self.take()?;
                Expr {
                    at: t.pos,
                    kind: Kind::Number(word),
                }
            }
            "None" | "Some" | "Ok" | "Err" => {
                let name = self.take()?;
                let kind = if name.text == "None" {
                    Kind::Name("None")
                } else {
                    Kind::Call(name.text, self.group(|c| c.argument(depth + 1))?)
                };
                Expr { at: t.pos, kind }
            }
            _ => {
                let name = self.name()?.text;
                let kind = if self.peek().text == "{" && self.types.records.contains_key(name) {
                    let args = self.type_list(|c| c.type_name())?;
                    let Type::Struct(id) = self.types.record(t.pos, name, args)? else {
                        unreachable!()
                    };
                    Kind::New(id, self.group(|c| c.argument(depth + 1))?)
                } else if self.peek().text == "{" {
                    let types = self.type_arguments(name, t.pos)?;
                    Kind::Generic(name, types, self.group(|c| c.argument(depth + 1))?)
                } else if self.peek().text == "(" {
                    self.types.call_types(name, t.pos)?;
                    Kind::Call(name, self.group(|c| c.argument(depth + 1))?)
                } else {
                    Kind::Name(name)
                };
                Expr { at: t.pos, kind }
            }
        };
        loop {
            // Bind to the completed place, before dispatching a following method.
            let marker = self.marker()?;
            if marker != Pass::Read {
                if matches!(left.kind, Kind::Mark(..)) || matches!(self.peek().text, "!" | "#") {
                    return Err(left
                        .at
                        .error("E_SYNTAX", "借用・移動の記号は1つだけ指定してください"));
                }
                left = Expr {
                    at: left.at,
                    kind: Kind::Mark(marker, Box::new(left)),
                };
            }
            if !matches!(self.peek().text, "." | "[") {
                break;
            }

            let access = self.take()?;
            if access.text == "[" {
                self.binary_ops += 1;
                if self.binary_ops > 48 {
                    return Err(access.pos.error("E_SYNTAX", "添字の入れ子が深すぎます"));
                }
                let index = self.expr(1, depth + 1)?;
                self.expect("]")?;
                left = Expr {
                    at: access.pos,
                    kind: Kind::Index(Box::new(left), Box::new(index)),
                };
                continue;
            }
            let field = self.name()?;
            self.binary_ops += 1;
            if self.binary_ops > 48 {
                return Err(field.pos.error("E_SYNTAX", "フィールド参照が深すぎます"));
            }
            let kind = if self.peek().text == "{" {
                let Kind::Name(module) = left.kind else {
                    return Err(field.pos.error(
                        "E_GENERIC",
                        "総称関数はモジュール名に続けて指定してください",
                    ));
                };
                let types = self.type_list(|c| c.type_name())?;
                Kind::Imported(module, field, types, self.group(|c| c.argument(depth + 1))?)
            } else if self.peek().text == "(" {
                if matches!(field.text, "get" | "pop") {
                    self.types.item_options(field.pos, field.text == "pop")?;
                }
                if let Some(unit) = crate::vm::Measure::access(field.text) {
                    self.types.application(field.pos, unit.element(), None)?;
                }
                Kind::Method(
                    Box::new(left),
                    field,
                    self.group(|c| c.argument(depth + 1))?,
                )
            } else {
                Kind::Field(Box::new(left), field)
            };
            left = Expr {
                at: field.pos,
                kind,
            };
        }
        if min <= 9 && self.peek().text == "as" {
            let at = self.take()?.pos;
            let destination = self.type_name()?;
            left = Expr {
                at,
                kind: Kind::Cast(Box::new(left), destination),
            };
        }
        let mut allow_power = t.text != "-";
        let mut logical = None;
        // Count across parentheses too, bounding the depth of left-associated trees.
        while let Some((op, prec)) = Op::parse(self.peek().text) {
            if prec < min {
                break;
            }
            let at = self.take()?.pos;
            if matches!(op, Op::And | Op::Or) {
                let and = matches!(op, Op::And);
                if logical.replace(and).is_some_and(|prior| prior != and) {
                    return Err(at.error(
                        "E_LOGIC",
                        "and と or を組み合わせるときは括弧で順序を示してください",
                    ));
                }
            }
            if matches!(op, Op::Pow) {
                if !allow_power {
                    return Err(at.error("E_POWER", if t.text == "-" {
                        "負号と累乗の順序を (-2) ** 2 または -(2 ** 2) のように指定してください"
                    } else {
                        "累乗の順序を (2 ** 3) ** 2 または 2 ** (3 ** 2) のように指定してください"
                    }));
                }
                allow_power = false;
            }
            self.binary_ops += 1;
            if self.binary_ops > 48 {
                return Err(at.error("E_SYNTAX", "演算の連続が試作版の上限を超えました"));
            }
            let right = self.expr(prec + 1, depth + 1)?;
            left = Expr {
                at,
                kind: Kind::Binary(op, Box::new(left), Box::new(right)),
            };
        }
        while min == 1 && self.peek().text == "|>" {
            let at = self.take()?.pos;
            self.binary_ops += 1;
            if self.binary_ops > 48 {
                return Err(at.error("E_PIPE", "パイプラインが長すぎます"));
            }
            let name = self.name()?;
            let generic = if self.peek().text == "{" {
                Some(self.type_arguments(name.text, name.pos)?)
            } else {
                None
            };
            self.types.call_types(name.text, name.pos)?;
            let mut args = vec![Arg {
                piped: true,
                name: None,
                expr: left,
            }];
            if self.peek().text == "(" {
                let more = self.group(|c| c.argument(depth + 1))?;
                if more.is_empty() {
                    return Err(at.error("E_PIPE", "追加の引数がない場合は () を省いてください"));
                }
                args.extend(more);
            }
            left = Expr {
                at: name.pos,
                kind: if let Some(t) = generic {
                    Kind::Generic(name.text, t, args)
                } else {
                    Kind::Call(name.text, args)
                },
            };
        }
        // A choice binds after the full pipeline, including Boolean operators.
        if min == 1 && self.peek().text == "?" {
            let at = self.take()?.pos;
            let yes = self.expr(1, depth + 1)?;
            self.expect(":")?;
            let no = self.expr(1, depth + 1)?;
            for part in [&left, &yes, &no] {
                let mut nested = None;
                visit_expr(part, &mut |node| {
                    if matches!(node.kind, Kind::Conditional(..)) {
                        nested = Some(node.at);
                    }
                });
                if let Some(pos) = nested {
                    return Err(pos.error(
                        "E_TERNARY",
                        "三項演算子は入れ子にできません。先に let で値を受けてください",
                    ));
                }
            }
            left = Expr {
                at,
                kind: Kind::Conditional(Box::new(left), Box::new(yes), Box::new(no)),
            };
        }
        Ok(left)
    }
}

pub(crate) fn visit_expr(e: &Expr<'_>, visit: &mut impl FnMut(&Expr<'_>)) {
    use Kind::*;
    visit(e);
    match &e.kind {
        Unit | Text(_) | Char(_) | Number(_) | Bool(_) | Name(_) => {}
        Cast(x, _) | Try(x) | Field(x, _) | Mark(_, x) | Not(x) | Invert(x) | Neg(x) => {
            visit_expr(x, visit)
        }
        Conditional(test, yes, no) => {
            visit_expr(test, visit);
            visit_expr(yes, visit);
            visit_expr(no, visit);
        }
        Binary(_, x, y) | Index(x, y) | Entry(x, y) => {
            visit_expr(x, visit);
            visit_expr(y, visit);
        }
        Sequence(xs) | Tuple(xs) | Interpolate(xs) => {
            for x in xs {
                visit_expr(x, visit);
            }
        }
        Method(_, _, args)
        | Imported(_, _, _, args)
        | New(_, args)
        | Generic(_, _, args)
        | Call(_, args) => {
            if let Method(receiver, ..) = &e.kind {
                visit_expr(receiver, visit);
            }
            for arg in args {
                visit_expr(&arg.expr, visit);
            }
        }
    }
}

type Lines<'s> = std::vec::IntoIter<Line<'s>>;

fn unexpected_default(at: Pos) -> crate::Diagnostic {
    at.error(
        "E_DEFAULT_ARM",
        "if に default は続けられません。複数の分岐には when を使い、default: を最後に置いてください",
    )
}

fn block_end(line: &Line<'_>, parent: usize, opening: Pos) -> Result<bool> {
    let first = line.tokens[0];
    match first.text {
        "" => Err(first.pos.error(
            "E_END",
            format!("{}行目のブロックに終端の . が必要です", opening.line),
        )),
        "." if line.depth == parent && line.tokens.len() == 2 => Ok(true),
        "." => Err(first.pos.error(
            "E_END",
            format!(
                "{}行目のブロックは単独行の . で閉じてください",
                opening.line
            ),
        )),
        _ => Ok(false),
    }
}

// A when arm ends at the next heading or the single dot closing the when.
// Nested statements consume their own dots before control returns here.
fn when_block<'s>(
    subject: Option<Expr<'s>>,
    lines: &mut Lines<'s>,
    parent: usize,
    opening: Pos,
    types: &Types,
) -> Result<Stmt<'s>> {
    if parent > 24 {
        return Err(opening.error("E_SYNTAX", "ブロックの入れ子が試作版の上限を超えました"));
    }
    let mut arms: Vec<WhenArm<'s>> = Vec::new();
    loop {
        let line = lines.next().unwrap();
        let first = line.tokens[0];
        let at = first.pos;
        if block_end(&line, parent, opening)? {
            if arms.is_empty() {
                return Err(if subject.is_some() {
                    at.error("E_MATCH", "match には候補が必要です")
                } else {
                    at.error("E_WHEN", "when には条件が必要です")
                });
            }
            return Ok(if let Some(s) = subject {
                Stmt::Match(s, arms)
            } else {
                Stmt::When(arms)
            });
        }
        if first.text == "else" && line.tokens.get(1).is_some_and(|token| token.text == ":") {
            return Err(at.error(
                "E_DEFAULT_ARM",
                "末尾の分岐には else: の代わりに default: を使ってください",
            ));
        }
        if line.depth == parent + 1 {
            if arms
                .last()
                .is_some_and(|arm| arm.condition.is_none() && arm.patterns.is_empty())
            {
                return Err(at.error("E_DEFAULT_ARM", "default: は分岐の最後に一度だけ書けます"));
            }
            let mut row = Cursor::new(line, types);
            let mut patterns = vec![];
            let condition = if first.text == "default" {
                if arms.is_empty() {
                    return Err(
                        at.error("E_DEFAULT_ARM", "default: の前に条件または候補が必要です")
                    );
                }
                row.take()?;
                None
            } else if subject.is_some() {
                loop {
                    let value = row.expr(1, 0)?;
                    let upper = if row.peek().text == ".." {
                        row.take()?;
                        Some(row.expr(1, 0)?)
                    } else {
                        None
                    };
                    patterns.push((value, upper));
                    if row.peek().text != "," {
                        break;
                    }
                    row.take()?;
                }
                None
            } else {
                Some(row.expr(1, 0)?)
            };
            row.expect(":")?;
            row.finish()?;
            arms.push(WhenArm {
                patterns,
                condition,
                body: Vec::new(),
            });
        } else if line.depth == parent + 2 && !arms.is_empty() {
            arms.last_mut()
                .unwrap()
                .body
                .push(statement(line, lines, types, false)?);
        } else {
            return Err(at.error("E_SYNTAX", "when または match の見出しを確認してください"));
        }
    }
}

fn block<'s>(
    lines: &mut Lines<'s>,
    parent: usize,
    opening: Pos,
    types: &Types,
) -> Result<Vec<Stmt<'s>>> {
    if parent > 24 {
        return Err(opening.error("E_SYNTAX", "ブロックの入れ子が試作版の上限を超えました"));
    }
    let mut body = vec![];
    loop {
        let line = lines.next().unwrap(); // lex always includes the EOF sentinel
        let first = line.tokens[0];
        let at = first.pos;
        if block_end(&line, parent, opening)? {
            return Ok(body);
        }
        if first.text == "default" {
            return Err(unexpected_default(at));
        }
        body.push(statement(line, lines, types, false)?);
    }
}

// A REPL entry may be a bare expression, but function and block bodies still
// enforce the file grammar.
// Ignore calls and named arguments inside an index.
fn is_assignment(tokens: &[Token<'_>]) -> bool {
    let mut brackets = 0usize;
    for t in tokens.iter().skip(1) {
        match t.text {
            "[" => brackets += 1,
            "]" => brackets = brackets.saturating_sub(1),
            "(" if brackets == 0 => return false,
            "=" | "+=" | "-=" | "*=" | "/=" | "%=" if brackets == 0 => return true,
            _ => {}
        }
    }
    false
}

fn statement<'s>(
    line: Line<'s>,
    lines: &mut Lines<'s>,
    types: &Types,
    interactive: bool,
) -> Result<Stmt<'s>> {
    let first = line.tokens[0];
    let at = first.pos;
    let depth = line.depth;
    let mut row = Cursor::new(line, types);
    let stmt = match first.text {
        "const" => {
            return Err(at.error("E_RESERVED", "const は廃止されました。let を使ってください"));
        }
        "let" | "var" => {
            let mode = if row.take()?.text == "let" {
                Mode::Let
            } else {
                Mode::Var
            };
            if row.peek().text == "(" {
                let names = row.group(|c| c.name())?;
                if names.len() < 2 {
                    return Err(at.error("E_TUPLE", "分割には2つ以上の名前が必要です"));
                }
                row.expect("=")?;
                let value = row.expr(1, 0)?;
                row.finish()?;
                return Ok(Stmt::Unpack(mode, names, value));
            }
            let name = row.name()?;
            let annotation = if row.peek().text == "=" {
                None
            } else {
                Some(row.type_name()?)
            };
            let init = if mode == Mode::Let && annotation.is_some() && row.peek().text.is_empty() {
                None
            } else {
                row.expect("=")?;
                let tokens = row.tokens.as_slice();
                if tokens.get(1).is_some_and(|t| matches!(t.text, "&" | "!"))
                    && tokens.get(2).is_some_and(|t| t.text == ".")
                    && tokens.get(3).is_some_and(|t| t.text == "slice")
                {
                    if mode != Mode::Let || annotation.is_some() {
                        return Err(at.error(
                            "E_SLICE",
                            "スライスは let 名前 = 対象&.slice(開始, 個数) の形で宣言してください",
                        ));
                    }
                    let owner = row.name()?;
                    let mutable = row.take()?.text == "!";
                    row.expect(".")?;
                    row.expect("slice")?;
                    let args = row.group(|c| c.argument(1))?;
                    row.finish()?;
                    return Ok(Stmt::Slice(name, owner, mutable, args));
                }
                Some(row.expr(1, 0)?)
            };
            Stmt::Declare(mode, name, annotation, init)
        }
        "unsafe" => {
            row.take()?;
            row.expect("(")?;
            let scope = row.name()?;
            if !matches!(scope.text, "mmio" | "call") {
                return Err(scope
                    .pos
                    .error("E_UNSAFE", "現在使える種類は mmio と call です"));
            }
            row.expect(",")?;
            let reason = row.expr(1, 0)?;
            let Kind::Text(text) = reason.kind else {
                return Err(reason
                    .at
                    .error("E_UNSAFE", "理由には文字列リテラルが必要です"));
            };
            if text.trim().is_empty() {
                return Err(reason.at.error("E_UNSAFE", "unsafe の理由が空です"));
            }
            row.expect(")")?;
            row.expect(":")?;
            row.finish()?;
            return Ok(Stmt::Unsafe(scope, text, block(lines, depth, at, types)?));
        }
        "default" => return Err(unexpected_default(at)),
        "when" | "match" => {
            row.take()?;
            let subject = if first.text == "match" {
                Some(row.expr(1, 0)?)
            } else {
                None
            };
            row.expect(":")?;
            row.finish()?;
            return when_block(subject, lines, depth, at, types);
        }
        "break" | "continue" => Stmt::LoopControl(at, row.take()?.text == "break"),
        "for" if row.tokens.as_slice().get(2).is_some_and(|t| t.text == "in") => {
            row.take()?;
            let name = row.name()?;
            row.expect("in")?;
            if row.peek().text != "range" && !row.tokens.as_slice().iter().any(|t| t.text == "..") {
                let items = row.expr(1, 0)?;
                row.expect(":")?;
                row.finish()?;
                return Ok(Stmt::Each(name, items, block(lines, depth, at, types)?));
            }
            let args = if row.peek().text == "range" {
                row.take()?;
                row.group(|c| c.argument(0))?
            } else {
                let number = |row: &mut Cursor<'_, 's>| -> Result<(Arg<'s>, i64)> {
                    let sign = row.peek().text == "-";
                    let pos = row.peek().pos;
                    if sign {
                        row.take()?;
                    }
                    let n = row.take()?;
                    let value = if sign {
                        format!("-{}", n.text)
                    } else {
                        n.text.to_string()
                    }
                    .parse::<i64>()
                    .map_err(|_| {
                        pos.error(
                            "E_RANGE",
                            ".. の両端は Int リテラルです。変数には range を使ってください",
                        )
                    })?;
                    let expr = Expr {
                        at: n.pos,
                        kind: Kind::Number(n.text),
                    };
                    let expr = if sign {
                        Expr {
                            at: pos,
                            kind: Kind::Neg(Box::new(expr)),
                        }
                    } else {
                        expr
                    };
                    Ok((
                        Arg {
                            piped: false,
                            name: None,
                            expr,
                        },
                        value,
                    ))
                };
                let (a, start) = number(&mut row)?;
                row.expect("..")?;
                let (b, end) = number(&mut row)?;
                let one = Expr {
                    at,
                    kind: Kind::Number("1"),
                };
                let expr = if start > end {
                    Expr {
                        at,
                        kind: Kind::Neg(Box::new(one)),
                    }
                } else {
                    one
                };
                vec![
                    a,
                    b,
                    Arg {
                        piped: false,
                        name: None,
                        expr,
                    },
                ]
            };
            row.expect(":")?;
            row.finish()?;
            Stmt::Range(name, args, block(lines, depth, at, types)?)
        }
        "if" | "for" => {
            row.take()?;
            let repeat = first.text == "for";
            let condition = if repeat && row.peek().text == ":" {
                Expr {
                    at,
                    kind: Kind::Bool(true),
                }
            } else {
                row.expr(1, 0)?
            };
            row.expect(":")?;
            row.finish()?;
            Stmt::Branch {
                at,
                repeat,
                condition,
                body: block(lines, depth, at, types)?,
            }
        }
        "defer" => {
            row.take()?;
            Stmt::Defer(row.expr(1, 0)?)
        }
        "return" => {
            row.take()?;
            Stmt::Return(
                at,
                if row.peek().text.is_empty() {
                    None
                } else {
                    Some(row.expr(1, 0)?)
                },
            )
        }
        _ if is_assignment(row.tokens.as_slice()) => {
            let name = row.name()?;
            let index = if row.peek().text == "[" {
                row.take()?;
                let index = row.expr(1, 0)?;
                row.expect("]")?;
                Some(index)
            } else {
                None
            };
            let mut path = vec![];
            while row.peek().text == "." {
                row.take()?;
                path.push(row.name()?);
                if path.len() > 128 {
                    return Err(at.error("E_SYNTAX", "フィールド参照が深すぎます"));
                }
            }
            if !matches!(row.peek().text, "=" | "+=" | "-=" | "*=" | "/=" | "%=") {
                return Err(row.peek().pos.error("E_SYNTAX", "代入演算子が必要です"));
            }
            let assign = row.take()?;
            let mut rhs = row.expr(1, 0)?;
            let operator = Op::parse(&assign.text[..1]).map(|(op, _)| (op, assign.pos));
            if let Some(index) = index {
                row.finish()?;
                return Ok(Stmt::SetItem(name, index, path, operator, rhs));
            }
            if let Some((op, _)) = operator {
                let mut lhs = Expr {
                    at,
                    kind: Kind::Name(name.text),
                };
                for &field in &path {
                    lhs = Expr {
                        at: field.pos,
                        kind: Kind::Field(Box::new(lhs), field),
                    };
                }
                rhs = Expr {
                    at: assign.pos,
                    kind: Kind::Binary(op, Box::new(lhs), Box::new(rhs)),
                };
            }
            Stmt::Assign(name, path, rhs)
        }
        _ => {
            let expr = row.expr(1, 0)?;
            row.finish()?;
            if !interactive
                && !matches!(
                    expr.kind,
                    Kind::Call(..) | Kind::Generic(..) | Kind::Imported(..) | Kind::Method(..)
                )
            {
                return Err(at.error("E_SYNTAX", "文には関数呼び出しが必要です"));
            }
            Stmt::Expr(expr)
        }
    };
    row.finish()?;
    Ok(stmt)
}

pub(crate) fn prompt_module<'s>(
    templates: Vec<Line<'s>>,
    input: Vec<Line<'s>>,
    mut types: Types,
) -> Result<(Stmt<'s>, Module<'s>)> {
    let (templates, interface_names) = interfaces::collect(templates, &mut types)?;
    let (_, templates) = generics::collect(templates, &mut types)?;
    let stmt = prompt(input, &types)?;
    let mut functions = vec![];
    generics::specialize(&templates, &mut types, &mut functions)?;
    generics::validate(&templates, &types, &functions, &[])?;
    let structs = generics::layouts(&templates, &mut types)?;
    let factory = (!templates.is_empty()).then(|| Factory::new(templates, types, 0));
    Ok((
        stmt,
        Module {
            interface_names,
            factory,
            functions,
            structs,
            aliases: vec![],
            constants: vec![],
        },
    ))
}

pub(crate) fn prompt<'s>(input: Vec<Line<'s>>, types: &Types) -> Result<Stmt<'s>> {
    let mut lines = input.into_iter();
    let line = lines.next().unwrap();
    let stmt = statement(line, &mut lines, types, true)?;
    if let Some(line) = lines.next()
        && !line.tokens[0].text.is_empty()
    {
        return Err(line.tokens[0]
            .pos
            .error("E_SYNTAX", "一度に一つの文を入力してください"));
    }
    Ok(stmt)
}

pub(crate) fn check_profile(lines: &[Line<'_>], profile: crate::Profile) -> Result<()> {
    // Inspect before template collection so unused declarations cannot hide
    // restricted operations in an Application compilation.
    if profile == crate::Profile::Application
        && let Some(t) = lines
            .iter()
            .flat_map(|l| &l.tokens)
            .find(|t| matches!(t.text, "unsafe" | "mmio_read_u32" | "mmio_write_u32"))
    {
        return Err(t.pos.error("E_SYSTEM", "unsafe と MMIO は System 専用です"));
    }
    Ok(())
}
pub(crate) fn parse(source: &str, profile: crate::Profile) -> Result<Module<'_>> {
    let lines = lex(source)?;
    check_profile(&lines, profile)?;
    parse_lines(lines, Types::default())
}
pub(crate) fn parse_lines<'s>(input: Vec<Line<'s>>, types: Types) -> Result<Module<'s>> {
    if input.iter().any(|l| {
        l.depth == 0
            && (matches!(
                l.tokens[0].text,
                "pub" | "fn" | "struct" | "alias" | "enum" | "interface"
            ) || (l.tokens[0].text == "unsafe" && l.tokens[1].text == "fn"))
    }) || input.len() == 1
    {
        return module(input, types);
    }
    // Top-level statements share a single entry scope. Keep their original
    // token coordinates rather than adding a synthetic line of source.
    let at = input[0].tokens[0].pos;
    let mut lines = input.into_iter();
    let mut body = vec![];
    while let Some(line) = lines.next() {
        if line.tokens[0].text.is_empty() {
            break;
        }
        body.push(statement(line, &mut lines, &types, false)?);
    }
    Ok(Module {
        interface_names: vec![],
        factory: None,
        aliases: vec![],
        constants: vec![],
        structs: types.generated(),
        functions: vec![Function {
            named_only: false,
            restricted: false,
            name: Token {
                text: "main",
                pos: at,
            },
            owner: None,
            public: false,
            origins: vec![],
            specialization: vec![],
            params: vec![],
            result: Type::Unit,
            body,
        }],
    })
}

pub(crate) fn module<'s>(mut input: Vec<Line<'s>>, mut types: Types) -> Result<Module<'s>> {
    let mut published = std::collections::HashSet::new();
    for line in &mut input {
        if line.depth == 0 && line.tokens[0].text == "pub" && line.tokens[1].text == "interface" {
            return Err(line.tokens[1].pos.error(
                "E_IMPORT",
                "interface はファイル内限定です。公開する処理は pub fn で定義してください",
            ));
        }
        if line.depth == 0
            && line.tokens[0].text == "pub"
            && matches!(line.tokens[1].text, "struct" | "enum")
        {
            if line.tokens.get(3).is_some_and(|t| t.text == "{") {
                return Err(line.tokens[0]
                    .pos
                    .error("E_IMPORT", "総称構造体の公開には未対応です"));
            }
            published.insert(line.tokens.remove(0).pos.line);
        }
    }
    // Register names first so functions and fields may refer to later declarations.
    for line in &input {
        if line.depth == 0
            && matches!(line.tokens[0].text, "struct" | "enum")
            && line.tokens.get(2).is_none_or(|t| t.text != "{")
        {
            let name = line.tokens[1];
            if types.named.iter().any(|n| n == name.text) || types.aliases.contains_key(name.text) {
                return Err(name.pos.error("E_DUP", "構造体名が重複しています"));
            }
            types.named.push(name.text.into());
        }
    }
    let (input, interface_names) = interfaces::collect(input, &mut types)?;
    let (input, templates) = generics::collect(input, &mut types)?;
    let mut aliases = vec![];
    let types = &mut types;
    let mut structs = vec![];
    let mut constants = vec![];
    let mut lines = input.into_iter();
    let mut functions = vec![];
    while let Some(line) = lines.next() {
        let opening = line.tokens[0];
        if opening.text.is_empty() {
            if templates.is_empty()
                && interface_names.is_empty()
                && functions.is_empty()
                && structs.is_empty()
                && aliases.is_empty()
            {
                return Err(opening.pos.error("E_SYNTAX", "関数を定義してください"));
            }
            break;
        }
        let mut row = Cursor::new(line, types);
        if opening.text == "alias" {
            row.take()?;
            let name = row.name()?;
            let ty = row.alias()?;
            row.finish()?;
            if types.named.iter().any(|n| n == name.text)
                || types.records.contains_key(name.text)
                || types.aliases.insert(name.text.into(), ty.clone()).is_some()
            {
                return Err(name.pos.error("E_DUP", "型名が重複しています"));
            }
            aliases.push((name, ty));
            continue;
        }
        if opening.text == "const" {
            return Err(opening
                .pos
                .error("E_RESERVED", "const は廃止されました。let を使ってください"));
        }
        if opening.text == "let" {
            row.take()?;
            let name = row.name()?;
            let annotation = if row.peek().text == "=" {
                None
            } else {
                Some(row.type_name()?)
            };
            row.expect("=")?;
            let value = row.expr(1, 0)?;
            row.finish()?;
            constants.push(Global {
                name,
                annotation,
                value,
            });
            continue;
        }
        if matches!(opening.text, "struct" | "enum") {
            row.take()?;
            let name = row.name()?;
            row.expect(":")?;
            row.finish()?;
            let mut fields = vec![];
            let mut variants = vec![];
            let mut methods = false;
            let mut public_fields = published.contains(&opening.pos.line).then(Vec::new);
            while let Some(line) = lines.next() {
                let first = line.tokens[0];
                if first.text.is_empty() {
                    return Err(first.pos.error(
                        "E_END",
                        format!("{}行目の構造体に終端の . が必要です", opening.pos.line),
                    ));
                }
                if first.text == "." {
                    if line.depth != 0 || line.tokens.len() != 2 {
                        return Err(first
                            .pos
                            .error("E_END", "構造体は単独行の . で閉じてください"));
                    }
                    break;
                }
                let mut field = Cursor::new(line, types);
                if opening.text == "enum" {
                    let variant = field.name()?;
                    let payload = if field.peek().text == "(" {
                        field.group(|c| c.param(true))?
                    } else {
                        vec![]
                    };
                    field.finish()?;
                    variants.push((variant, payload));
                    continue;
                }
                if matches!(first.text, "fn" | "unsafe")
                    || (first.text == "pub"
                        && field
                            .tokens
                            .as_slice()
                            .get(1)
                            .is_some_and(|t| matches!(t.text, "fn" | "unsafe")))
                {
                    methods = true;
                    functions.push(function(field, &mut lines, Some(name.text))?);
                    continue;
                }
                if methods {
                    return Err(first
                        .pos
                        .error("E_FIELD", "フィールドはメソッドより前に宣言してください"));
                }
                if first.text == "pub" {
                    field.take()?;
                    public_fields
                        .as_mut()
                        .ok_or_else(|| {
                            first
                                .pos
                                .error("E_PRIVATE", "フィールドの公開には pub struct が必要です")
                        })?
                        .push(field.peek().text);
                }
                fields.push(field.param(true)?);
                field.finish()?;
            }
            if opening.text == "enum" && variants.is_empty() {
                return Err(name.pos.error("E_ENUM", "列挙型には候補が必要です"));
            }
            structs.push(Struct {
                public_fields,
                instance: None,
                generated: None,
                name,
                fields,
                variants,
            });
            continue;
        }
        functions.push(function(row, &mut lines, None)?);
    }
    generics::specialize(&templates, types, &mut functions)?;
    generics::validate(&templates, types, &functions, &constants)?;
    let base = structs.len();
    structs.extend(generics::layouts(&templates, types)?);
    let factory = if templates.is_empty() {
        None
    } else {
        Some(Factory::new(templates, std::mem::take(types), base))
    };
    Ok(Module {
        interface_names,
        factory,
        aliases,
        functions,
        structs,
        constants,
    })
}

fn function<'s>(
    mut row: Cursor<'_, 's>,
    lines: &mut Lines<'s>,
    owner: Option<&'s str>,
) -> Result<Function<'s>> {
    let opening = row.peek().pos;
    let public = row.peek().text == "pub";
    if public {
        row.take()?;
    }
    let restricted = row.peek().text == "unsafe";
    if restricted {
        row.take()?;
    }
    row.expect("fn")?;
    let name = row.name()?;
    if restricted && matches!(name.text, "main" | "drop") {
        return Err(name.pos.error(
            "E_UNSAFE",
            "自動的に呼ぶ main と drop は unsafe にできません",
        ));
    }
    let named_only = row.named_only()?;
    let mut receiver = owner;
    let params = row.group(|c| {
        if let Some(ty) = receiver.take() {
            let name = c.peek();
            c.expect("self")?;
            let pass = c.marker()?;
            Ok(Param {
                name,
                ty: Type::Struct(c.types.named.iter().position(|n| n == ty).unwrap()),
                pass,
                default: None,
            })
        } else {
            c.param(false)
        }
    })?;
    if receiver.is_some() {
        return Err(name.pos.error(
            "E_SELF",
            "第1引数には self、self!、self# のいずれかが必要です",
        ));
    }
    let result = if row.peek().text == ":" {
        Type::Unit
    } else if row.is_slice() {
        row.slice_type()?
    } else {
        let ty = row.type_name()?;
        let at = row.peek().pos;
        match row.peek().text {
            "!" => {
                row.take()?;
                if ty.borrowed() {
                    return Err(at.error("E_LIFETIME", "借用を重ねた戻り値は指定できません"));
                }
                Type::Exclusive(crate::Element::from_type(ty, at)?)
            }
            "&" => {
                row.take()?;
                match ty {
                    Type::String => Type::StaticString,
                    Type::Struct(id) => Type::View(id),
                    _ => return Err(at.error("E_LIFETIME", "借用を返せるのは String と構造体です")),
                }
            }
            _ => ty,
        }
    };
    let mut origins = vec![];
    if row.peek().text == "from" {
        row.take()?;
        loop {
            origins.push(row.name()?);
            if row.peek().text != "," {
                break;
            }
            row.take()?;
        }
    }
    row.expect(":")?;
    row.finish()?;
    let body = block(lines, usize::from(owner.is_some()), opening, row.types)?;
    Ok(Function {
        named_only,
        restricted,
        name,
        owner,
        public,
        origins,
        specialization: vec![],
        params,
        result,
        body,
    })
}

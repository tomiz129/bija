#[derive(Clone, Copy, Debug)]
struct Pos {
    line: usize,
    column: usize,
}

#[derive(Debug, Clone)]
pub struct Diagnostic {
    pub line: usize,
    pub column: usize,
    pub code: &'static str,
    pub message: String,
}
impl Pos {
    fn error(self, code: &'static str, message: impl Into<String>) -> Diagnostic {
        Diagnostic {
            line: self.line,
            column: self.column,
            code,
            message: message.into(),
        }
    }
}
impl std::fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{}:{} [{}] {}",
            self.line, self.column, self.code, self.message
        )
    }
}
impl std::error::Error for Diagnostic {}
type Result<T> = std::result::Result<T, Diagnostic>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Type {
    Int,
    Bool,
    Unit,
    Struct(usize),
    View(usize),
    Exclusive(Element),
    Sequence(Element, Option<usize>),
    Slice(Element,bool),
    Keyed(Element, Option<Element>),
    String,
    StaticString,
    Char,
    Byte,
    I8,
    I16,
    I32,
    U16,
    U32,
    U64,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Element {
    Int,
    Bool,
    Char,
    Byte,
    I8,
    I16,
    I32,
    U16,
    U32,
    U64,
    StaticString,
    String,
    Struct(usize),
}
impl Element {
    fn ty(self) -> Type {
        match self {
            Self::Int => Type::Int,
            Self::Bool => Type::Bool,
            Self::Char => Type::Char,
            Self::Byte => Type::Byte,
Self::I8=>Type::I8,
Self::I16=>Type::I16,
Self::I32=>Type::I32,
Self::U16=>Type::U16,
Self::U32=>Type::U32,
Self::U64=>Type::U64,
            Self::String => Type::String,
            Self::StaticString => Type::StaticString,
            Self::Struct(id) => Type::Struct(id),
        }
    }
    fn from_type(ty: Type, at: Pos) -> Result<Self> {
        Ok(match ty {
            Type::Int => Self::Int,
            Type::Bool => Self::Bool,
            Type::Char => Self::Char,
            Type::Byte => Self::Byte,
Type::I8=>Self::I8,
Type::I16=>Self::I16,
Type::I32=>Self::I32,
Type::U16=>Self::U16,
Type::U32=>Self::U32,
Type::U64=>Self::U64,
            Type::String => Self::String,
            Type::StaticString => Self::StaticString,
            Type::Struct(id) => Self::Struct(id),
            _ => return Err(at.error("E_TYPE", "Unit または多次元の要素型は未対応です")),
        })
    }
}
impl Type {
    fn borrowed(self)->bool{matches!(self, Self::StaticString|Self::View(_)|Self::Slice(..)|Self::Exclusive(_))}
    fn target(self)->Self{
        match self {Self::StaticString=>Self::String,Self::View(id)=>Self::Struct(id),Self::Exclusive(e)=>e.ty(),other=>other}
    }
    fn bits(self)->Option<u32>{
        match self {
            Self::Byte|Self::I8=>Some(8),
            Self::I16|Self::U16=>Some(16),
            Self::I32|Self::U32=>Some(32),
            Self::Int|Self::U64=>Some(64),
            _=>None
        }
    }
    fn signed(self)->bool{ matches!(self,Self::I8|Self::I16|Self::I32|Self::Int) }

    fn auto_copy(self) -> bool {
        self.borrowed() || self.bits().is_some() || matches!(self, Self::Bool | Self::Unit | Self::Char)
    }
    fn equatable(self) -> bool {
        self.bits().is_some() || self.text() || matches!(self, Self::Bool | Self::Char)
    }
    fn text(self) -> bool {
        matches!(self, Self::String | Self::StaticString)
    }
    fn require(self, actual: Self, at: Pos) -> Result<()> {
        if self == actual {
            Ok(())
        } else {
            Err(at.error("E_TYPE", format!("期待型 {self:?}、実際の型 {actual:?}")))
        }
    }
}

#[derive(Clone, Copy, Debug)]
enum Op {
    Add,
    Sub,
    Mul,
    Div,
    Rem,
    BitAnd,
    BitOr,
    Xor,
    Shl,
    Shr,
    And,
    Or,
    Pow,
    Lt,
    Le,
    Gt,
    Ge,
    Eq,
    Ne,
}
impl Op {
    fn parse(s: &str) -> Option<(Self, u8)> {
        use Op::*;
        Some(match s {
            "and" => (And, 1),
            "or" => (Or, 1),
            "<" => (Lt, 2),
            "<=" => (Le, 2),
            ">" => (Gt, 2),
            ">=" => (Ge, 2),
            "==" => (Eq, 2),
            "!=" => (Ne, 2),
            "|" => (BitOr, 3),
            "^" => (Xor, 4),
            "&" => (BitAnd, 5),
            "<<" => (Shl, 6),
            ">>" => (Shr, 6),
            "+" => (Add, 7),
            "-" => (Sub, 7),
            "*" => (Mul, 8),
            "/" => (Div, 8),
            "%" => (Rem, 8),
            "**" => (Pow, 9),
            _ => return None,
        })
    }
}

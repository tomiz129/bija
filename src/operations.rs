#[derive(Debug, Clone, Copy)]
pub(crate) enum Addition {
    Wrapping,
    Saturating,
    Checked(usize),
}
#[derive(Debug, Clone, Copy)]
pub(crate) enum SetOp {
    Union,
    Intersection,
    Difference,
}
pub(crate) struct WriteBack {
    pub window_owner:Option<usize>,
    pub param: usize,
    pub slot: usize,
    pub path: Vec<usize>,
}

#[derive(Clone, PartialEq, Eq)]
pub(crate) enum Case {
    Int(i128, i128),
    Bool(bool),
    Char(char),
    Text(String),
    Variant(usize),
}
impl Case {
    pub(crate) fn accepts(&self, v: &Value) -> bool {
        match (self, v) {
            (Self::Int(a, b), n) => n.integer().is_some_and(|v| (*a..=*b).contains(&v)),
            (Self::Bool(a), Value::Bool(b)) => a == b,
            (Self::Char(a), Value::Char(b)) => a == b,
            (Self::Text(a), Value::String(s) | Value::Literal(s)) => a == s.as_str(),
            (Self::Variant(i), Value::Struct(r)) => r.tag == Some(*i),
            _ => false,
        }
    }
}

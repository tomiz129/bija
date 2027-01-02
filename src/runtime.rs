use crate::{Op, Pos, Program, Result, Type};
use std::io::Write;

pub(crate) const CALL_LIMIT: usize = 16_384;

pub(crate) fn check_call_depth(callers: usize, at: Pos) -> Result<()> {
    // The current frame is not in the suspended callers list.
    if callers >= CALL_LIMIT - 1 {
        return Err(at.error("R_STACK", format!("関数の呼び出しが上限の {CALL_LIMIT} 段を超えます")));
    }
    Ok(())
}
#[path = "input.rs"]
mod input;
#[path = "tcp.rs"]
mod tcp;

use std::sync::{Arc, OnceLock};
use unicode_segmentation::UnicodeSegmentation;
#[derive(Debug)]
pub struct Text {
    data: Arc<String>,
    range: std::ops::Range<usize>,
    length: OnceLock<usize>,
}
impl Text {
    pub fn new(data: String) -> Arc<Self> {
        Arc::new(Self {
            range: 0..data.len(),
            data: Arc::new(data),
            length: OnceLock::new(),
        })
    }
    fn view(&self, offset: usize, len: usize) -> Arc<Self> {
        let start = self.range.start + offset;
        Arc::new(Self {
            data: self.data.clone(),
            range: start..start + len,
            length: OnceLock::new(),
        })
    }
    pub fn as_str(&self) -> &str {
        &self.data[self.range.clone()]
    }
}
impl PartialEq for Text {
    fn eq(&self, other: &Self) -> bool {
        self.as_str() == other.as_str()
    }
}
impl Eq for Text {}
#[derive(Clone, Copy, Debug)]
pub(crate) enum Measure {
    Graphemes,
    Chars,
    Bytes,
}
impl Measure {
    pub(crate) fn access(name: &str) -> Option<Self> {
        match name {
            "at" => Some(Self::Graphemes),
            "char_at" => Some(Self::Chars),
            "byte_at" => Some(Self::Bytes),
            _ => None,
        }
    }
    pub(crate) fn element(self) -> Type {
        match self {
            Self::Graphemes => Type::StaticString,
            Self::Chars => Type::Char,
            Self::Bytes => Type::Byte,
        }
    }
    fn at(self, text: &Text, index: i64) -> Option<Value> {
        let i = usize::try_from(index).ok()?;
        let s = text.as_str();
        if i >= s.len() {
            return None;
        }
        match self {
            Self::Graphemes => {
                let (offset, g) = s.grapheme_indices(true).nth(i)?;
                Some(Value::Literal(text.view(offset, g.len())))
            }
            Self::Chars => s.chars().nth(i).map(Value::Char),
            Self::Bytes => s.as_bytes().get(i).copied().map(Value::Byte),
        }
    }
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Record {
    owner: Arc<()>,
    pub(crate) id: usize,
    pub(crate) tag: Option<usize>,
    pub(crate) fields: Vec<Value>,
}
// Drain uniquely owned descendants iteratively, including boxed enum payloads.
// Shared records are released by whichever owner takes the last reference.
impl Drop for Record {
    fn drop(&mut self) {
        let mut pending=std::mem::take(&mut self.fields);
        while let Some(value)=pending.pop() {
            match value {
                Value::Struct(record) => {
                    if let Some(mut r)=Arc::into_inner(record) {
                        pending.append(&mut r.fields);
                    }
                }
                Value::Items(items) | Value::Window(items,..) => {
                    if let Some(mut a)=Arc::into_inner(items) {
                        pending.append(&mut a.items);
                    }
                }
                _=>{}
            }
        }
    }
}
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Items {
    owner: Arc<()>,
    ty: Type,
    pub(crate) items: Vec<Value>,
}
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum Value {
    Items(Arc<Items>),
    Window(Arc<Items>, std::ops::Range<usize>, bool),
    Int(i64),
    I8(i8),
    I16(i16),
    I32(i32),
    U16(u16),
    U32(u32),
    U64(u64),
    Char(char),
    Byte(u8),
    Literal(Arc<Text>),
    String(Arc<Text>),
    Bool(bool),
    Unit,
    Struct(Arc<Record>),
}

impl Items {
    // Map storage is interleaved key/value pairs. Other collections have
    // one cell per item. Never search a value as if it were a key.
    fn width(ty: Type) -> usize {
        if matches!(ty, Type::Keyed(_, Some(_))) {
            2
        } else {
            1
        }
    }
    fn locate(&self, key: &Value) -> Option<usize> {
        let width = Self::width(self.ty);
        self.items
            .iter()
            .step_by(width)
            .position(|k| k.equal(key))
            .map(|i| i * width)
    }
}
impl Value {
    pub(crate) fn elements(&self) -> &[Value] {
        match self {
            Self::Items(a) => &a.items,
            Self::Window(a, range, _) => &a.items[range.clone()],
            _ => unreachable!(),
        }
    }
    pub(crate) fn integer(&self) -> Option<i128> {
        match self {
            Self::Int(n) => Some(i128::from(*n)),
            Self::Byte(n) => Some(i128::from(*n)),
            Self::I8(n) => Some(i128::from(*n)),
            Self::I16(n) => Some(i128::from(*n)),
            Self::I32(n) => Some(i128::from(*n)),
            Self::U16(n) => Some(i128::from(*n)),
            Self::U32(n) => Some(i128::from(*n)),
            Self::U64(n) => Some(i128::from(*n)),
            _ => None,
        }
    }
    pub(crate) fn checked(n: i128, ty: Type, at: Pos, code: &'static str) -> Result<Self> {
        match ty {
            Type::Int => i64::try_from(n).ok().map(Self::Int),
            Type::Byte => u8::try_from(n).ok().map(Self::Byte),
            Type::I8 => i8::try_from(n).ok().map(Self::I8),
            Type::I16 => i16::try_from(n).ok().map(Self::I16),
            Type::I32 => i32::try_from(n).ok().map(Self::I32),
            Type::U16 => u16::try_from(n).ok().map(Self::U16),
            Type::U32 => u32::try_from(n).ok().map(Self::U32),
            Type::U64 => u64::try_from(n).ok().map(Self::U64),
            _ => None,
        }
        .ok_or_else(|| at.error(code, format!("{ty:?} の範囲を超えました")))
    }

    pub(crate) fn render(&self) -> String {
        match self {
            Self::Byte(b) => b.to_string(),
            Self::Char(ch) => ch.to_string(),
            Self::Int(n) => n.to_string(),
            Self::I8(n) => n.to_string(),
            Self::I16(n) => n.to_string(),
            Self::I32(n) => n.to_string(),
            Self::U16(n) => n.to_string(),
            Self::U32(n) => n.to_string(),
            Self::U64(n) => n.to_string(),
            Self::Bool(b) => b.to_string(),
            Self::String(s) | Self::Literal(s) => s.as_str().to_owned(),
            _ => unreachable!("non-printable type"),
        }
    }
    pub(crate) fn record(owner: &Arc<()>, id: usize, fields: Vec<Value>) -> Self {
        Self::Struct(Arc::new(Record {
            owner: owner.clone(),
            tag: None,
            id,
            fields,
        }))
    }
    pub(crate) fn ty(&self) -> Type {
        match self {
            Self::Int(_) => Type::Int,
            Self::I8(_) => Type::I8,
            Self::I16(_) => Type::I16,
            Self::I32(_) => Type::I32,
            Self::U16(_) => Type::U16,
            Self::U32(_) => Type::U32,
            Self::U64(_) => Type::U64,
            Self::Byte(_) => Type::Byte,
            Self::Char(_) => Type::Char,
            Self::Literal(_) => Type::StaticString,
            Self::String(_) => Type::String,
            Self::Bool(_) => Type::Bool,
            Self::Unit => Type::Unit,
            Self::Struct(r) => Type::Struct(r.id),
            Self::Items(a) => a.ty,
            Self::Window(a, _, mutable) => {
                let Type::Sequence(item, _) = a.ty else {
                    unreachable!()
                };
                Type::Slice(item, *mutable)
            }
        }
    }
}
impl Value {
    fn equal(&self, other: &Self) -> bool {
        use Value::*;
        match (self, other) {
            (Literal(x) | String(x), Literal(y) | String(y)) => x == y,
            _ => self == other,
        }
    }
}
impl Op {
    pub(crate) fn apply(self, a: Value, b: Value, at: Pos, code: &'static str) -> Result<Value> {
        use Op::*;
        use Value::*;
        if matches!(self, Eq | Ne) {
            let equal = a.equal(&b);
            return Ok(Bool(equal == matches!(self, Eq)));
        }
        let ty = a.ty();
        let bits = ty.bits().expect("typed arithmetic");
        let x = a.integer().unwrap();
        let y = b.integer().unwrap();
        let min = -(1i128 << (bits - 1));
        let n = match self {
            Add => x.checked_add(y),
            Sub => x.checked_sub(y),
            Mul => x.checked_mul(y),
            Div | Rem if y == 0 => {
                return Err(at.error(
                    if code == "E_OVERFLOW" {
                        "E_ZERO"
                    } else {
                        "R_ZERO"
                    },
                    "0 では割れません",
                ));
            }
            Div | Rem if ty.signed() && x == min && y == -1 => None,
            Div => x.checked_div(y),
            Rem => x.checked_rem(y),
            BitAnd => Some(x & y),
            BitOr => Some(x | y),
            Xor => Some(x ^ y),
            Shl | Shr if !(0..i128::from(bits)).contains(&y) => {
                return Err(at.error(
                    if code == "E_OVERFLOW" {
                        "E_SHIFT"
                    } else {
                        "R_SHIFT"
                    },
                    format!("シフト量は 0 以上 {bits} 未満です"),
                ));
            }
            Shl => {
                let modulus = 1i128 << bits;
                let low = (x << y) & (modulus - 1);
                Some(if ty.signed() && low >= modulus / 2 {
                    low - modulus
                } else {
                    low
                })
            }
            Shr => Some(x >> y),
            And | Or => unreachable!("logical operations use branches"),
            Pow if y < 0 => {
                return Err(at.error("R_EXPONENT", "Int の累乗には 0 以上の指数が必要です"));
            }
            Pow => match x {
                // These bases remain representable even for exponents beyond u32.
                0 if y > 0 => Some(0),
                1 => Some(1),
                -1 => Some(if y % 2 == 0 { 1 } else { -1 }),
                _ => u32::try_from(y).ok().and_then(|n| x.checked_pow(n)),
            },
            Lt => return Ok(Bool(x < y)),
            Le => return Ok(Bool(x <= y)),
            Gt => return Ok(Bool(x > y)),
            Ge => return Ok(Bool(x >= y)),
            Eq | Ne => unreachable!(),
        };
        let value = n.ok_or_else(|| at.error(code, format!("{ty:?} の範囲を超えました")))?;
        Value::checked(value, ty, at, code)
    }
}

// Only frame-local slots are cleared. Values on the expression stack and
// copies retained by the caller keep their backing storage alive.
pub(crate) fn release(stack: &mut [Value], start: usize, end:usize) {
    for value in stack[start..end].iter_mut().rev() {
        *value=Value::Unit;
    }
}

pub(crate) fn commit_argument(
    stack: &mut [Value],
    base: usize,
    slot: usize,
    path: &[usize],
    owner: Option<usize>,
    value: Value,
) {
    if let Some(owner) = owner {
        let Value::Window(items, _, true) = &value else {
            unreachable!()
        };
        stack[base + owner] = Value::Items(items.clone());
    }
    update(&mut stack[base + slot], path, value);
}

#[inline]
pub(crate) fn item_at<T>(items: &[T], i: i64, at: Pos) -> Result<&T> {
    items.get(i as usize).ok_or_else(|| {
        at.error("R_INDEX", format!("長さ {} に対し添字 {i} は範囲外です", items.len()))
    })
}

pub(crate) fn update(mut dest: &mut Value, path: &[usize], value: Value) {
    for &index in path {
        let Value::Struct(record) = dest else {
            unreachable!()
        };
        dest = &mut Arc::make_mut(record).fields[index];
    }
    *dest = value;
}

impl Program {
    fn option(&self, id: usize, value: Option<Value>) -> Value {
        Value::Struct(Arc::new(Record {
            owner: self.identity().clone(),
            id,
            tag: Some(usize::from(value.is_none())),
            fields: value.into_iter().collect(),
        }))
    }
    fn strings(&self, items: Vec<Value>) -> Value {
        Value::Items(Arc::new(Items {
            owner: self.identity().clone(),
            ty: Type::Sequence(crate::Element::String, None),
            items,
        }))
    }
    pub(crate) fn op_sequence(&self, stack: &mut Vec<Value>, ty: Type, count: usize) {
        let items = stack.split_off(stack.len() - count);
        stack.push(Value::Items(Arc::new(Items {
            owner: self.identity().clone(),
            ty,
            items,
        })));
    }
    pub(crate) fn op_get_item(&self, stack: &mut Vec<Value>, id: usize) {
        let Value::Int(index) = stack.pop().unwrap() else {
            unreachable!()
        };
        let items = stack.pop().unwrap();
        let value = usize::try_from(index)
            .ok()
            .and_then(|i| items.elements().get(i))
            .cloned()
            .map(|v| match v {
                Value::String(s) => Value::Literal(s),
                v => v,
            });
        stack.push(self.option(id, value));
    }
    pub(crate) fn op_pop_item(
        &self,
        stack: &mut Vec<Value>,
        base: usize,
        id: usize,
        write: &crate::compiler::WriteBack,
    ) {
        let Value::Items(mut items) = stack.pop().unwrap() else {
            unreachable!()
        };
        let slot = &mut stack[base + write.slot];
        update(slot, &write.path, Value::Unit);
        let value = Arc::make_mut(&mut items).items.pop();
        update(slot, &write.path, Value::Items(items));
        stack.push(self.option(id, value));
    }
    pub(crate) fn op_keyed(
        &self,
        stack: &mut Vec<Value>,
        ty: Type,
        count: usize,
        at: Pos,
    ) -> Result<()> {
        let width = Items::width(ty);
        let cells = stack.split_off(stack.len() - count * width);
        for i in (0..cells.len()).step_by(width) {
            if cells[..i].iter().step_by(width).any(|k| k.equal(&cells[i])) {
                return Err(at.error("R_DUP", "初期値のキーが重複しています"));
            }
        }
        stack.push(Value::Items(Arc::new(Items {
            ty,
            items: cells,
            owner: self.identity().clone(),
        })));
        Ok(())
    }
    pub(crate) fn op_map_read(
        &self,
        stack: &mut Vec<Value>,
        option: Option<usize>,
        at: Pos,
    ) -> Result<()> {
        let key = stack.pop().unwrap();
        let Value::Items(a) = stack.pop().unwrap() else {
            unreachable!()
        };
        let value = a.locate(&key).map(|i| a.items[i + 1].clone());
        stack.push(if let Some(id) = option {
            self.option(
                id,
                value.map(|v| match v {
                    Value::String(s) => Value::Literal(s),
                    v => v,
                }),
            )
        } else {
            value.ok_or_else(|| at.error("R_KEY", "Map にキーがありません"))?
        });
        Ok(())
    }
    pub(crate) fn op_map_update(
        &self,
        stack: &mut Vec<Value>,
        base: usize,
        slot: usize,
        at: Pos,
    ) -> Result<()> {
        let value = stack.pop().unwrap();
        let key = stack.pop().unwrap();
        let Value::Items(a) = &mut stack[base + slot] else {
            unreachable!()
        };
        let i = a
            .locate(&key)
            .ok_or_else(|| at.error("R_KEY", "新規追加には add を使ってください"))?;
        Arc::make_mut(a).items[i + 1] = value;
        Ok(())
    }
    pub(crate) fn op_edit_keys(
        &self,
        stack: &mut Vec<Value>,
        base: usize,
        write: &crate::compiler::WriteBack,
        add: bool,
        map: bool,
    ) {
        let value = (add && map).then(|| stack.pop().unwrap());
        let key = stack.pop().unwrap();
        let Value::Items(mut a) = stack.pop().unwrap() else {
            unreachable!()
        };
        let slot = &mut stack[base + write.slot];
        let index = a.locate(&key);
        let changed = add == index.is_none();
        if changed {
            update(slot, &write.path, Value::Unit);
            let cells = &mut Arc::make_mut(&mut a).items;
            if let Some(i) = index {
                cells.drain(i..i + if map { 2 } else { 1 });
            } else {
                cells.push(key);
                cells.extend(value);
            }
            update(slot, &write.path, Value::Items(a));
        }
        stack.push(Value::Bool(changed));
    }
    pub(crate) fn op_combine(&self, stack: &mut Vec<Value>, op: crate::compiler::SetOp) {
        use crate::compiler::SetOp;
        let Value::Items(b) = stack.pop().unwrap() else {
            unreachable!()
        };
        let Value::Items(a) = stack.pop().unwrap() else {
            unreachable!()
        };
        let items = match op {
            SetOp::Union => a
                .items
                .iter()
                .chain(b.items.iter().filter(|k| a.locate(k).is_none()))
                .cloned()
                .collect(),
            SetOp::Intersection | SetOp::Difference => a
                .items
                .iter()
                .filter(|k| b.locate(k).is_some() == matches!(op, SetOp::Intersection))
                .cloned()
                .collect(),
        };
        stack.push(Value::Items(Arc::new(Items {
            ty: a.ty,
            owner: self.identity().clone(),
            items,
        })));
    }
    pub(crate) fn op_contains(&self, stack: &mut Vec<Value>) {
        let value = stack.pop().unwrap();
        let items = stack.pop().unwrap();
        let found = match &items {
            Value::String(s) | Value::Literal(s) => {
                let (Value::String(needle) | Value::Literal(needle)) = &value else {
                    unreachable!()
                };
                s.as_str().contains(needle.as_str())
            }
            Value::Items(a) => a.locate(&value).is_some(),
            _ => items.elements().iter().any(|v| v.equal(&value)),
        };
        stack.push(Value::Bool(found));
    }
    pub(crate) fn op_count(&self, stack: &mut Vec<Value>) {
        let a = stack.pop().unwrap();
        stack.push(Value::Int(
            (a.elements().len() / Items::width(a.ty())) as i64,
        ));
    }
    pub(crate) fn op_window(&self, stack: &mut Vec<Value>, mutable: bool, at: Pos) -> Result<()> {
        let Value::Int(count) = stack.pop().unwrap() else {
            unreachable!()
        };
        let Value::Int(start) = stack.pop().unwrap() else {
            unreachable!()
        };
        let Value::Items(items) = stack.pop().unwrap() else {
            unreachable!()
        };
        let bad = || at.error("R_SLICE", "開始位置と要素数が範囲外です");
        let start = usize::try_from(start).map_err(|_| bad())?;
        let count = usize::try_from(count).map_err(|_| bad())?;
        let end = start
            .checked_add(count)
            .filter(|n| *n <= items.items.len())
            .ok_or_else(bad)?;
        stack.push(Value::Window(items, start..end, mutable));
        Ok(())
    }
    pub(crate) fn op_set_window(
        &self,
        stack: &mut Vec<Value>,
        base: usize,
        slot: usize,
        owner: usize,
        path: &[usize],
        at: Pos,
    ) -> Result<()> {
        let value = stack.pop().unwrap();
        let Value::Int(index) = stack.pop().unwrap() else {
            unreachable!()
        };
        let Value::Window(mut items, range, true) =
            std::mem::replace(&mut stack[base + slot], Value::Unit)
        else {
            unreachable!()
        };
        let bad = || at.error("R_INDEX", "スライスの範囲外です");
        let index = usize::try_from(index)
            .ok()
            .filter(|i| *i < range.len())
            .ok_or_else(bad)?;
        if owner != slot {
            stack[base + owner] = Value::Unit;
        }
        update(&mut Arc::make_mut(&mut items).items[range.start + index], path, value);
        if owner != slot {
            stack[base + owner] = Value::Items(items.clone());
        }
        stack[base + slot] = Value::Window(items, range, true);
        Ok(())
    }
    pub(crate) fn op_index(&self, stack: &mut Vec<Value>, at: Pos) -> Result<()> {
        let Value::Int(i) = stack.pop().unwrap() else {
            unreachable!()
        };
        let a = stack.pop().unwrap();
        stack.push(item_at(a.elements(), i, at)?.clone());
        Ok(())
    }
    pub(crate) fn op_set_item(
        &self,
        stack: &mut Vec<Value>,
        base: usize,
        slot: usize,
        path: &[usize],
        at: Pos,
    ) -> Result<()> {
        let value = stack.pop().unwrap();
        let Value::Int(i) = stack.pop().unwrap() else {
            unreachable!()
        };
        let Value::Items(a) = &mut stack[base + slot] else {
            unreachable!()
        };
        let item = Arc::make_mut(a)
            .items
            .get_mut(i as usize)
            .ok_or_else(|| at.error("R_INDEX", "添字が範囲外です"))?;
        update(item, path, value);
        Ok(())
    }
    pub(crate) fn op_append(
        &self,
        stack: &mut Vec<Value>,
        base: usize,
        write: &crate::compiler::WriteBack,
    ) {
        let value = stack.pop().unwrap();
        let Value::Items(mut a) = stack.pop().unwrap() else {
            unreachable!()
        };
        let slot = &mut stack[base + write.slot];
        update(slot, &write.path, Value::Unit);
        Arc::make_mut(&mut a).items.push(value);
        update(slot, &write.path, Value::Items(a));
        stack.push(Value::Unit);
    }
    pub(crate) fn op_each(&self, stack: &mut [Value], base: usize, slot: usize) -> Result<bool> {
        let base = base + slot;
        let Value::Int(i) = stack[base + 1] else {
            unreachable!()
        };
        if let Some(v) = stack[base].elements().get(i as usize) {
            stack[base + 2] = v.clone();
            stack[base + 1] = Value::Int(i + Items::width(stack[base].ty()) as i64);
        } else {
            return Ok(true);
        }
        Ok(false)
    }
    pub(crate) fn op_variant(&self, stack: &mut Vec<Value>, id: usize, tag: usize, count: usize) {
        let fields = stack.split_off(stack.len() - count);
        stack.push(Value::Struct(Arc::new(Record {
            owner: self.identity().clone(),
            id,
            tag: Some(tag),
            fields,
        })));
    }
    pub(crate) fn op_box(&self, stack: &mut Vec<Value>, id:usize, err:usize, result:usize) {
        let item=stack.pop().unwrap();
        let mut payload=Vec::new();
        let failed=payload.try_reserve_exact(1).is_err();
        if !failed { payload.push(item); }
        stack.push(Value::record(self.identity(),if failed {err} else {id},payload));
        self.op_variant(stack,result,usize::from(failed),1);
    }
    pub(crate) fn op_make(&self, stack: &mut Vec<Value>, id: usize, count: usize) {
        let fields = stack.split_off(stack.len() - count);
        stack.push(Value::record(self.identity(), id, fields));
    }
    pub(crate) fn op_field(&self, stack: &mut Vec<Value>, i: usize) {
        let Value::Struct(r) = stack.pop().unwrap() else {
            unreachable!()
        };
        stack.push(r.fields[i].clone());
    }
    pub(crate) fn op_update(
        &self,
        stack: &mut Vec<Value>,
        base: usize,
        slot: usize,
        path: &[usize],
    ) {
        let value = stack.pop().unwrap();
        update(&mut stack[base + slot], path, value);
    }
    pub(crate) fn op_range_start(
        &self,
        stack: &mut Vec<Value>,
        base: usize,
        slot: usize,
        at: Pos,
    ) -> Result<bool> {
        let index = base + slot;
        for i in (0..3).rev() {
            stack[index + i] = stack.pop().unwrap();
        }
        let [Value::Int(first), Value::Int(last), Value::Int(step)] = &stack[index..index + 3]
        else {
            unreachable!()
        };
        if *step == 0 {
            return Err(at.error("R_RANGE", "range の step に 0 は使えません"));
        }
        if (*step > 0 && first > last) || (*step < 0 && first < last) {
            return Ok(true);
        }
        Ok(false)
    }
    pub(crate) fn op_range_next(
        &self,
        stack: &mut [Value],
        base: usize,
        slot: usize,
    ) -> Result<bool> {
        let index = base + slot;
        let [Value::Int(i), Value::Int(last), Value::Int(step)] = &stack[index..index + 3] else {
            unreachable!()
        };
        // A step past the representable domain is also past the endpoint.
        if let Some(next) = i.checked_add(*step)
            && (if *step > 0 {
                next <= *last
            } else {
                next >= *last
            })
        {
            stack[index] = Value::Int(next);
            return Ok(true);
        }
        Ok(false)
    }
    pub(crate) fn op_add_with(
        &self,
        stack: &mut Vec<Value>,
        mode: crate::compiler::Addition,
        at: Pos,
    ) -> Result<()> {
        use crate::compiler::Addition;
        let b = stack.pop().unwrap();
        let a = stack.pop().unwrap();
        let ty = a.ty();
        // Every sum of two supported integers is exact in i128.
        let sum = a.integer().unwrap() + b.integer().unwrap();
        let span = 1i128 << ty.bits().unwrap();
        let min = if ty.signed() { -span / 2 } else { 0 };
        let max = min + span - 1;
        let make = |n| Value::checked(n, ty, at, "R_OVERFLOW");
        stack.push(match mode {
            Addition::Wrapping => make((sum - min).rem_euclid(span) + min)?,
            Addition::Saturating => make(sum.clamp(min, max))?,
            Addition::Checked(id) => self.option(id, make(sum).ok()),
        });
        Ok(())
    }
    pub(crate) fn op_cast(&self, stack: &mut Vec<Value>, ty: Type, at: Pos) -> Result<()> {
        let n = stack.pop().unwrap().integer().unwrap();
        stack.push(Value::checked(n, ty, at, "R_OVERFLOW")?);
        Ok(())
    }
    #[inline]
    pub(crate) fn op_apply(&self, stack: &mut Vec<Value>, op: Op, at: Pos) -> Result<()> {
        let b = stack.pop().unwrap();
        let a = stack.pop().unwrap();
        if let (Value::Int(x), Value::Int(y)) = (&a, &b) {
            use Op::*;
            let checked = |n: Option<i64>| n.map(Value::Int).ok_or_else(|| at.error("R_OVERFLOW","Int の範囲を超えました"));
            stack.push(match op {
                Add => checked(x.checked_add(*y))?,
                Sub => checked(x.checked_sub(*y))?,
                Mul => checked(x.checked_mul(*y))?,
                Lt => Value::Bool(x < y),
                Le => Value::Bool(x <= y),
                Gt => Value::Bool(x > y),
                Ge => Value::Bool(x >= y),
                Eq => Value::Bool(x == y),
                Ne => Value::Bool(x != y),
                _ => op.apply(a,b,at,"R_OVERFLOW")?,
            });
        } else {
            stack.push(op.apply(a,b,at,"R_OVERFLOW")?);
        }
        Ok(())
    }
    pub(crate) fn op_join(&self, stack: &mut Vec<Value>, count: usize) {
        let mut data = String::new();
        for part in stack.drain(stack.len() - count..) {
            match part {
                Value::String(s) | Value::Literal(s) => data.push_str(s.as_str()),
                Value::Int(n) => {
                    use std::fmt::Write;
                    write!(data, "{n}").unwrap();
                }
                _ => data.push_str(&part.render()),
            }
        }
        stack.push(Value::String(Text::new(data)));
    }
    pub(crate) fn op_text_at(&self, stack: &mut Vec<Value>, unit: Measure, id: usize) {
        let Value::Int(i) = stack.pop().unwrap() else {
            unreachable!()
        };
        let (Value::String(s) | Value::Literal(s)) = stack.pop().unwrap() else {
            unreachable!()
        };
        let value = unit.at(&s, i);
        stack.push(self.option(id, value));
    }
    pub(crate) fn op_length(&self, stack: &mut Vec<Value>, measure: Measure) {
        let (Value::String(s) | Value::Literal(s)) = stack.pop().unwrap() else {
            unreachable!()
        };
        let len = match measure {
            Measure::Graphemes => *s.length.get_or_init(|| s.as_str().graphemes(true).count()),
            Measure::Chars => s.as_str().chars().count(),
            Measure::Bytes => s.as_str().len(),
        };
        stack.push(Value::Int(len as i64));
    }
    pub(crate) fn op_arguments(
        &self,
        stack: &mut Vec<Value>,
        at: Pos,
        values: &[std::ffi::OsString],
    ) -> Result<()> {
        let items = values
            .iter()
            .map(|s| {
                s.to_str()
                    .map(|s| Value::String(Text::new(s.into())))
                    .ok_or_else(|| at.error("R_UTF8", "引数を UTF-8 として読めません"))
            })
            .collect::<Result<Vec<_>>>()?;
        stack.push(self.strings(items));
        Ok(())
    }
    pub(crate) fn op_trim(&self, stack: &mut Vec<Value>) {
        let (Value::String(s) | Value::Literal(s)) = stack.pop().unwrap() else {
            unreachable!()
        };
        let data = s.as_str();
        let tail = data.trim_start();
        stack.push(Value::Literal(
            s.view(data.len() - tail.len(), tail.trim_end().len()),
        ));
    }
    pub(crate) fn op_split(&self, stack: &mut Vec<Value>, at: Pos) -> Result<()> {
        let (Value::String(sep) | Value::Literal(sep)) = stack.pop().unwrap() else {
            unreachable!()
        };
        let (Value::String(s) | Value::Literal(s)) = stack.pop().unwrap() else {
            unreachable!()
        };
        if sep.as_str().is_empty() {
            return Err(at.error("R_SEPARATOR", "区切り文字列は空にできません"));
        }
        let items = s
            .as_str()
            .split(sep.as_str())
            .map(|part| Value::String(Text::new(part.into())))
            .collect();
        stack.push(self.strings(items));
        Ok(())
    }
    pub(crate) fn op_read_input(
        &self,
        stack: &mut Vec<Value>,
        csv: bool,
        result: usize,
        option: usize,
        input: &mut dyn std::io::BufRead,
    ) {
        let (tag, value) = match input::read(input, csv) {
            Ok(record) => {
                let payload = record.map(|v| match v {
                    input::Record::Line(s) => Value::String(Text::new(s)),
                    input::Record::Row(fields) => self.strings(
                        fields
                            .into_iter()
                            .map(|s| Value::String(Text::new(s)))
                            .collect(),
                    ),
                });
                (0, self.option(option, payload))
            }
            Err(message) => (1, Value::String(Text::new(message))),
        };
        stack.push(Value::Struct(Arc::new(Record {
            owner: self.identity().clone(),
            id: result,
            tag: Some(tag),
            fields: vec![value],
        })));
    }
    fn io_result(&self, id: usize, result: std::result::Result<Value, String>) -> Value {
        let (tag, value) = match result {
            Ok(value) => (0, value),
            Err(reason) => (1, Value::String(Text::new(reason))),
        };
        Value::Struct(Arc::new(Record {
            owner: self.identity().clone(),
            id,
            tag: Some(tag),
            fields: vec![value],
        }))
    }
    pub(crate) fn op_tcp_exchange(&self, stack: &mut Vec<Value>, id: usize) {
        let (Value::String(request) | Value::Literal(request)) = stack.pop().unwrap() else {
            unreachable!()
        };
        let Value::Int(port) = stack.pop().unwrap() else {
            unreachable!()
        };
        let (Value::String(host) | Value::Literal(host)) = stack.pop().unwrap() else {
            unreachable!()
        };
        let result = tcp::exchange(host.as_str(), port, request.as_str()).map(|data| {
            Value::Items(Arc::new(Items {
                owner: self.identity().clone(),
                ty: Type::Sequence(crate::Element::Byte, None),
                items: data.into_iter().map(Value::Byte).collect(),
            }))
        });
        stack.push(self.io_result(id, result));
    }
    pub(crate) fn op_decode_utf8(&self, stack: &mut Vec<Value>, id: usize) {
        let Value::Int(count) = stack.pop().unwrap() else {
            unreachable!()
        };
        let Value::Int(start) = stack.pop().unwrap() else {
            unreachable!()
        };
        let input = stack.pop().unwrap();
        let slice = start.checked_add(count).and_then(|end| {
            input
                .elements()
                .get(usize::try_from(start).ok()?..usize::try_from(end).ok()?)
        });
        let result = match slice {
            Some(values) => {
                let bytes = values
                    .iter()
                    .map(|v| {
                        let Value::Byte(n) = v else { unreachable!() };
                        *n
                    })
                    .collect();
                String::from_utf8(bytes)
                    .map(|s| Value::String(Text::new(s)))
                    .map_err(|_| "Invalid UTF-8".to_owned())
            }
            None => Err("Invalid byte range".to_owned()),
        };
        stack.push(self.io_result(id, result));
    }
    pub(crate) fn op_parse_int(&self, stack: &mut Vec<Value>, id: usize) {
        let (Value::String(s) | Value::Literal(s)) = stack.pop().unwrap() else {
            unreachable!()
        };
        let (tag, value) = match s.as_str().parse::<i64>() {
            Ok(n) => (0, Value::Int(n)),
            Err(err) => {
                use std::num::IntErrorKind::*;
                let message = match err.kind() {
                    PosOverflow | NegOverflow => "Int の範囲外です",
                    _ => "10進整数が必要です",
                };
                (1, Value::String(Text::new(message.into())))
            }
        };
        stack.push(Value::Struct(Arc::new(Record {
            owner: self.identity().clone(),
            id,
            tag: Some(tag),
            fields: vec![value],
        })));
    }
    pub(crate) fn op_read_text(&self, stack: &mut Vec<Value>) {
        let (Value::String(text) | Value::Literal(text)) = stack.pop().unwrap() else {
            unreachable!()
        };
        stack.push(Value::Literal(text));
    }
    // Model the virt UART. Guest addresses are never host pointers.
    pub(crate) fn op_mmio(&self,stack:&mut Vec<Value>,write:bool,at:Pos,output:&mut dyn Write)->Result<()> {
        if write {
            let Some(Value::U32(value))=stack.pop() else {unreachable!()};
            if stack.pop()!=Some(Value::U64(0x0900_0000)) {
                return Err(at.error("R_MMIO","UART 送信レジスタ以外には書き込めません"));
            }
            output.write_all(&[value as u8]).map_err(|e|at.error("R_OUTPUT",e.to_string()))?;
            stack.push(Value::Unit);
        } else {
            if stack.pop()!=Some(Value::U64(0x0900_0018)) {
                return Err(at.error("R_MMIO","UART 状態レジスタ以外は読み取れません"));
            }
            stack.push(Value::U32(0));
        }
        Ok(())
    }
    pub(crate) fn op_print(
        &self,
        stack: &mut Vec<Value>,
        output: &mut dyn Write,
        at: Pos,
    ) -> Result<()> {
        writeln!(output, "{}", stack.pop().unwrap().render())
            .map_err(|e| at.error("R_OUTPUT", e.to_string()))?;
        stack.push(Value::Unit);
        Ok(())
    }
}

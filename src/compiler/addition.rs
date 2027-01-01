use super::{Addition, Arg, Compiler, Instruction, Kind, Pass, Pos, Result, Type, Value};

impl Compiler<'_> {
    pub(super) fn addition(
        &mut self,
        name: &str,
        args: &[Arg<'_>],
        at: Pos,
    ) -> Result<(Type, Option<Value>)> {
        let [a, b] = args else {
            return Err(at.error("E_ARITY", "value と delta の2引数が必要です"));
        };
        match (a.name.map(|t| t.text), b.name.map(|t| t.text)) {
            (None, None) | (Some("value"), Some("delta")) | (Some("delta"), Some("value")) => {}
            (None, Some("delta")) if a.piped => {}
            (Some(x), Some(y)) if x == y => return Err(at.error("E_DUP", "引数名が重複しています")),
            (None, Some(_)) if !a.piped => {
                return Err(at.error("E_MIXED", "位置引数と名前付き引数は混在できません"));
            }
            (Some(_), None) => {
                return Err(at.error("E_MIXED", "位置引数と名前付き引数は混在できません"));
            }
            _ => return Err(at.error("E_ARG", "引数名は value と delta です")),
        }
        // Addition is commutative. Only a literal (no effects) may be deferred
        // until the other operand's type is known.
        let (first, second) = if matches!(a.expr.kind, Kind::Number(_))
            || matches!(&a.expr.kind,Kind::Neg(n) if matches!(n.kind,Kind::Number(_)))
        {
            (&b.expr, &a.expr)
        } else {
            (&a.expr, &b.expr)
        };
        let start = self.loans.len();
        let ty = self.expr(first)?.0;
        if ty.bits().is_none() {
            return Err(first.at.error("E_TYPE", "加算には整数が必要です"));
        }
        self.pass(first, Pass::Read, Pass::Read, ty, 0, &mut vec![])?;
        let rhs = self.contextual(second, Some(ty))?.0;
        self.env.require(ty, rhs, second.at)?;
        self.loans.truncate(start);
        let (mode, out) = match name {
            "wrapping_add" => (Addition::Wrapping, ty),
            "saturating_add" => (Addition::Saturating, ty),
            "checked_add" => {
                let option = format!("Option{{{}}}", self.env.type_name(ty));
                let id = self
                    .env
                    .layouts
                    .iter()
                    .position(|l| l.name == option)
                    .ok_or_else(|| at.error("E_TYPE", "加算結果の Option 型がありません"))?;
                (Addition::Checked(id), Type::Struct(id))
            }
            _ => unreachable!(),
        };
        self.emit(Instruction::AddWith(mode, at));
        Ok((out, None))
    }
}

use super::{Arg, Compiler, Environment, Expr, Kind, Pass, Pos, Result, Signature, Type};
use crate::parser::Function;
use std::collections::HashMap;

#[derive(Default, Clone)]
pub(super) struct Borrows {
    // Expression positions are unique within a specialization.
    pub(super) calls: HashMap<(usize, usize), Vec<usize>>,
    pub(super) returned: Vec<usize>,
    pub(super) return_path: Option<Vec<usize>>,
    pub(super) destination_path: Vec<usize>,
    pub(super) paths: HashMap<usize, Vec<usize>>,
    pub(super) destination: Option<(usize, usize)>,
    pub(super) aliases: HashMap<usize, usize>,
    labels: HashMap<usize, String>,
    pub(super) owners: HashMap<usize, String>,
    holders: HashMap<usize, Vec<usize>>,
    exclusive: std::collections::HashSet<usize>,
    pub(super) returned_fields: HashMap<(usize, usize), (usize, Vec<usize>)>,
    pub(super) held_fields: HashMap<usize, Vec<usize>>,
    projections: HashMap<usize, Vec<usize>>,
    accesses: Vec<(usize, usize, Pos, &'static str)>,
}

impl Environment {
    pub(super) fn carries_view(&self, ty: Type) -> bool {
        ty.borrowed() || matches!(ty, Type::Struct(id) if self.layouts[id].has_view)
    }
}
pub(super) fn contract(f: &Function<'_>, env: &Environment) -> Result<Option<Vec<usize>>> {
    if !env.carries_view(f.result) {
        if !f.origins.is_empty() {
            return Err(f.origins[0]
                .pos
                .error("E_FROM", "所有値の戻り値には from は不要です"));
        }
        return Ok(Some(vec![]));
    }
    if matches!(f.result, Type::Exclusive(_))
        && (env.carries_view(f.result.target()) || env.destructor(f.result.target()).is_some())
    {
        return Err(f
            .name
            .pos
            .error("E_LIFETIME", "借用を含む型の可変借用は返せません"));
    }
    if let Type::View(id) = f.result
        && !env.layouts[id].variants.is_empty()
    {
        return Err(f
            .name
            .pos
            .error("E_LIFETIME", "列挙型の借用戻り値は未対応です"));
    }
    let candidates: Vec<_> = f
        .params
        .iter()
        .enumerate()
        .filter(|(_, p)| {
            if matches!(f.result, Type::Exclusive(_)) {
                return p.pass == Pass::Mut
                    && (p.ty == f.result.target() || matches!(p.ty, Type::Struct(_)));
            }
            if let Type::Slice(item, mutable) = f.result {
                return matches!(p.ty,Type::Sequence(element,_) if element==item)
                    && (p.pass == Pass::Mut || !mutable && p.pass == Pass::Read);
            }
            matches!(p.pass, Pass::Read | Pass::Mut)
                && (p.ty == f.result.target()
                    || (matches!(f.result, Type::Struct(_)) && p.ty == Type::String)
                    || matches!(
                        p.ty,
                        Type::Struct(_) | Type::Sequence(..) | Type::Slice(..) | Type::Keyed(..)
                    ))
        })
        .map(|(i, _)| i)
        .collect();
    if f.origins.is_empty() {
        if f.public && candidates.len() > 1 {
            return Err(f.name.pos.error(
                "E_FROM",
                "公開関数では戻り値の借用元を from で列挙してください",
            ));
        }
        return Ok(if f.public { Some(candidates) } else { None });
    }
    let mut declared = vec![];
    for name in &f.origins {
        let Some(&i) = candidates
            .iter()
            .find(|&&i| f.params[i].name.text == name.text)
        else {
            return Err(name
                .pos
                .error("E_FROM", "戻り値の借用元にできる仮引数を指定してください"));
        };
        if declared.contains(&i) {
            return Err(name.pos.error("E_FROM", "借用元が重複しています"));
        }
        declared.push(i);
    }
    Ok(Some(declared))
}

pub(super) fn verify(f: &Function<'_>, sig: &mut Signature, mut roots: Vec<usize>) -> Result<()> {
    roots.sort_unstable();
    roots.dedup();
    for &i in &roots {
        let Some(p) = f.params.get(i) else {
            return Err(f
                .name
                .pos
                .error("E_LIFETIME", "関数内の値を借用したまま返せません"));
        };
        if !matches!(p.pass, Pass::Read | Pass::Mut) {
            return Err(p
                .name
                .pos
                .error("E_LIFETIME", "所有権を受け取った引数からは借用を返せません"));
        }
        if sig
            .sources
            .as_ref()
            .is_some_and(|declared| !declared.contains(&i))
        {
            return Err(p.name.pos.error(
                "E_FROM",
                format!(
                    "戻り値が {} も借用します。from の指定を確認してください",
                    p.name.text
                ),
            ));
        }
    }
    if matches!(sig.result, Type::Exclusive(_))
        && (roots.len() != 1 || sig.sources.as_ref().is_some_and(|s| s.len() != 1))
    {
        return Err(f.name.pos.error(
            "E_FROM",
            "可変借用を返すときは借用元を一つに限定してください",
        ));
    }
    if let Type::Slice(item, mutable) = sig.result {
        if mutable && (roots.len() != 1 || sig.sources.as_ref().is_some_and(|s| s.len() != 1)) {
            return Err(f
                .name
                .pos
                .error("E_FROM", "可変スライスの借用元は一つに限定してください"));
        }
        for &slot in &roots {
            let p = &f.params[slot];
            if !matches!(p.ty,Type::Sequence(element,_) if element==item)
                || mutable && p.pass != Pass::Mut
            {
                return Err(f.name.pos.error(
                    "E_LIFETIME",
                    "スライスは配列かリストの引数から返してください",
                ));
            }
        }
    }
    sig.sources.get_or_insert(roots);
    Ok(())
}
impl Compiler<'_> {
    pub(super) fn roots(&self, e: &Expr<'_>) -> Result<Vec<usize>> {
        if let Some(v) = self.borrows.calls.get(&(e.at.line, e.at.column)) {
            return Ok(v.clone());
        }
        match &e.kind {
            Kind::Text(_) => Ok(vec![]),
            Kind::Name(n) => Ok(match self.locals.get(*n) {
                Some(b)
                    if self.borrows.aliases.contains_key(&b.slot)
                        || matches!(b.ty, Type::Slice(..)) =>
                {
                    let mut roots = b.roots.clone();
                    roots.push(b.slot);
                    roots
                }
                Some(b)
                    if b.ty.borrowed()
                        || (self.env.carries_view(b.ty) && b.slot >= self.code.params.len()) =>
                {
                    b.roots.clone()
                }
                Some(b) => vec![b.slot],
                None => vec![],
            }),
            Kind::Index(base, _) | Kind::Field(base, _) | Kind::Mark(_, base) => self.roots(base),
            Kind::Method(base, name, _) if matches!(name.text, "trim" | "at" | "get") => {
                self.roots(base)
            }

            Kind::Conditional(_, yes, no) => {
                let mut roots = self.roots(yes)?;
                roots.extend(self.roots(no)?);
                roots.sort_unstable();
                roots.dedup();
                Ok(roots)
            }
            Kind::Try(inner) => self.roots(inner),
            _ => Err(e.at.error(
                "E_LIFETIME",
                "一時値の借用を保持できません。所有値を先に let で受けてください",
            )),
        }
    }
    // An aggregate keeps every source reachable from any supplied field.
    // Field order in the source need not match declaration order.
    pub(super) fn aggregate_roots(
        &mut self,
        at: Pos,
        params: &[super::Parameter],
        args: &[Arg<'_>],
    ) -> Result<()> {
        let mut roots = vec![];
        for (i, arg) in args.iter().enumerate() {
            let p = if let Some(n) = arg.name {
                params.iter().find(|p| p.name == n.text)
            } else {
                params.get(i)
            };
            if p.is_some_and(|p| self.env.carries_view(p.ty)) {
                roots.extend(self.roots(&arg.expr)?);
            }
        }
        roots.sort_unstable();
        roots.dedup();
        self.borrows.calls.insert((at.line, at.column), roots);
        Ok(())
    }
    // Collections may be edited or resized. Until individual element
    // lifetimes are tracked, do not store a view tied to a local owner.
    pub(super) fn storable(&self, ty: Type, e: &Expr<'_>) -> Result<()> {
        if self.env.destructor(ty).is_some() {
            return Err(e
                .at
                .error("E_DROP", "破棄処理のある値をコレクションに格納できません"));
        }
        if self.env.carries_view(ty) && !self.roots(e)?.is_empty() {
            return Err(e.at.error(
                "E_LIFETIME",
                "借用元に依存する値は格納できません。所有値に変換してください。文字列なら String(view) を使えます",
            ));
        }
        Ok(())
    }
    pub(super) fn record_call(
        &mut self,
        at: Pos,
        sig: &Signature,
        receiver: Option<&Expr<'_>>,
        args: &[Arg<'_>],
    ) -> Result<()> {
        if sig.restricted {
            self.require_permission("call", at)?;
        }
        self.check_resource(sig.result, at)?;
        if !self.env.carries_view(sig.result) {
            return Ok(());
        }
        let sources = sig.sources.as_ref().ok_or_else(|| {
            at.error(
                "E_INFER_FROM",
                "借用元を推論できません。再帰する関数の戻り値に from を指定してください",
            )
        })?;
        if matches!(sig.result, Type::Exclusive(_)) {
            if self.borrows.destination != Some((at.line, at.column)) {
                return Err(at.error("E_BORROW", "可変借用の戻り値は let で受けてください"));
            }
            self.borrows.destination_path = sig
                .path
                .clone()
                .ok_or_else(|| at.error("E_INFER_FROM", "可変借用の返却元を確定できません"))?;
            let Some(&slot) = sources.first() else {
                return Err(at.error("E_FROM", "可変借用の借用元が必要です"));
            };
            let source = if slot == 0 && receiver.is_some() {
                receiver
            } else {
                let n = slot - usize::from(receiver.is_some());
                args.iter()
                    .enumerate()
                    .find(|(i, a)| a.name.map_or(*i == n, |t| t.text == sig.params[slot].name))
                    .map(|(_, a)| Self::unmark(&a.expr).1)
            };
            let Some(Kind::Name(name)) = source.map(|v| &v.kind) else {
                return Err(at.error("E_BORROW", "可変借用の返却元には変数を指定してください"));
            };
            let b = &self.locals[*name];
            if self.borrows.aliases.contains_key(&b.slot) {
                return Err(at.error("E_BORROW", "可変借用の戻り値を重ねて保持できません"));
            }
            self.borrows
                .calls
                .insert((at.line, at.column), vec![b.slot]);
            return Ok(());
        }
        if let [slot] = sources.as_slice() {
            let source = if *slot == 0 && receiver.is_some() {
                receiver
            } else {
                let n = *slot - usize::from(receiver.is_some());
                args.iter()
                    .enumerate()
                    .find(|(i, a)| a.name.map_or(*i == n, |t| t.text == sig.params[*slot].name))
                    .map(|(_, a)| Self::unmark(&a.expr).1)
            };
            if let Some(source) = source
                && let Some((owner, path, _)) = self.projection(source)?
            {
                self.borrows
                    .returned_fields
                    .insert((at.line, at.column), (owner, path));
            }
        }
        let mut roots = vec![];
        for &slot in sources {
            if slot == 0
                && let Some(base) = receiver
            {
                roots.extend(self.roots(base)?);
                continue;
            }
            let n = slot - usize::from(receiver.is_some());
            let Some((_, arg)) = args
                .iter()
                .enumerate()
                .find(|(i, a)| a.name.map_or(*i == n, |t| t.text == sig.params[slot].name))
            else {
                return Err(at.error("E_LIFETIME", "戻り値の借用元となる引数を明示してください"));
            };
            if matches!(sig.result, Type::Slice(..))
                && !matches!(Self::unmark(&arg.expr).1.kind, Kind::Name(_))
            {
                return Err(arg.expr.at.error(
                    "E_LIFETIME",
                    "返すスライスの元には名前のある配列かリストを渡してください",
                ));
            }
            roots.extend(self.roots(&arg.expr)?);
        }
        roots.sort_unstable();
        roots.dedup();
        self.borrows.calls.insert((at.line, at.column), roots);
        Ok(())
    }
}

impl Borrows {
    pub(super) fn alias(&mut self, slot: usize, owner: usize) {
        self.exclusive(slot);
        self.aliases.insert(slot, owner);
        self.paths
            .insert(slot, std::mem::take(&mut self.destination_path));
    }
    // Before verification the binding has its own identity for liveness.
    // After verification it addresses the caller's slot without a runtime pointer.
    pub(super) fn lower_aliases(&self, code: &mut super::Code) {
        use super::Instruction::*;
        if self.aliases.is_empty() {
            return;
        }
        let redirect = |slot: &mut usize, path: &mut Vec<usize>| {
            if let Some(owner) = self.aliases.get(slot) {
                path.splice(0..0, self.paths[slot].iter().copied());
                *slot = *owner;
            }
        };
        for op in &mut code.ops {
            match op {
                Store(i) if self.aliases.contains_key(i) => *op = Drop,
                Load(i, _) => {
                    if let Some(owner) = self.aliases.get(i) {
                        *i = *owner;
                    }
                }
                Update(i, path, _) => redirect(i, path),
                Append(w) | PopItem(_, w) | EditKeys(w, ..) => redirect(&mut w.slot, &mut w.path),
                Call(_, writes, _) => {
                    for w in writes {
                        redirect(&mut w.slot, &mut w.path);
                    }
                }
                _ => {}
            }
        }
    }
    pub(super) fn exclusive(&mut self, slot: usize) {
        self.exclusive.insert(slot);
    }
    pub(super) fn read(&mut self, pc: usize, owner: usize, at: Pos) {
        if self
            .holders
            .get(&owner)
            .is_some_and(|ids| ids.iter().any(|i| self.exclusive.contains(i)))
        {
            self.accesses.push((pc, owner, at, "E_EXCLUSIVE"));
        }
    }
    pub(super) fn bind(&mut self, holder: usize, roots: &[usize], name: &str, line: usize) {
        if !roots.is_empty() {
            self.labels.insert(
                holder,
                if line == 0 {
                    name.to_string()
                } else {
                    format!("{name}（{line}行目）")
                },
            );
        }
        for &root in roots {
            if holder != root {
                self.holders.entry(root).or_default().push(holder);
            }
        }
    }
    pub(super) fn field_access(
        &mut self,
        pc: usize,
        owner: usize,
        at: Pos,
        code: &'static str,
        path: &[usize],
    ) {
        if self.holders.contains_key(&owner) {
            self.projections.insert(self.accesses.len(), path.to_vec());
            self.access(pc, owner, at, code);
        }
    }
    pub(super) fn access(&mut self, pc: usize, owner: usize, at: Pos, code: &'static str) {
        if self.holders.contains_key(&owner) {
            self.accesses.push((pc, owner, at, code));
        }
    }
    // Work backwards from reads to the defining store, including loop back
    // edges. Each local has a distinct slot, including disjoint scopes.
    pub(super) fn check(&self, code: &super::Code, retained: &[usize]) -> Result<()> {
        use super::Instruction::*;
        if self.accesses.is_empty() {
            return Ok(());
        }
        let mut predecessors = vec![Vec::new(); code.ops.len() + 1];
        let mut reads: HashMap<usize, Vec<(usize, Pos)>> = HashMap::new();
        for (pc, op) in code.ops.iter().enumerate() {
            match *op {
                Return => continue,
                Jump(next) => {
                    predecessors[next].push(pc);
                    continue;
                }
                TakeLive(_, next)
                | Each(_, next)
                | Test(_, _, next)
                | RangeStart(_, _, next)
                | RangeNext(_, next)
                | Unless(next)
                | ShortCircuit(_, next) => predecessors[next].push(pc),
                Load(i, at) | Take(i, at) | SetWindow(i, _, _, at) | Update(i, _, at) => {
                    reads.entry(i).or_default().push((pc, at))
                }
                _ => {}
            }
            predecessors[pc + 1].push(pc);
        }
        let mut conflicts: HashMap<usize, Vec<usize>> = HashMap::new();
        for (i, &(_, owner, _, _)) in self.accesses.iter().enumerate() {
            for &holder in &self.holders[&owner] {
                if let (Some(a), Some(b)) = (
                    self.projections.get(&i),
                    self.paths
                        .get(&holder)
                        .or_else(|| self.held_fields.get(&holder)),
                ) && !super::ownership::overlaps(a, b)
                {
                    continue;
                }
                if self.accesses[i].3 != "E_EXCLUSIVE" || self.exclusive.contains(&holder) {
                    conflicts.entry(holder).or_default().push(i);
                }
            }
        }
        let mut failures = vec![None; self.accesses.len()];
        for (slot, checks) in conflicts {
            let mut live = vec![None; code.ops.len()];
            let mut work = reads.remove(&slot).unwrap_or_default();
            if retained.contains(&slot) {
                work.push((code.ops.len() - 1, Pos { line: 0, column: 0 }));
            }
            while let Some((pc, at)) = work.pop() {
                if live[pc].is_some()
                    || matches!(code.ops[pc], Release(lo,hi) if (lo..hi).contains(&slot))
                    || matches!(code.ops[pc], Store(s)|Uninit(s)|Init(s,_) if s==slot)
                {
                    continue;
                }
                live[pc] = Some(at);
                work.extend(predecessors[pc].iter().map(|&p| (p, at)));
            }
            for i in checks {
                if let Some(at) = live[self.accesses[i].0]
                    && failures[i].is_none_or(|(_, prior)| slot < prior)
                {
                    failures[i] = Some((at, slot));
                }
            }
        }
        for (&(_, owner, at, kind), next) in self.accesses.iter().zip(failures) {
            if let Some((p, holder)) = next {
                let label = &self.labels[&holder];
                let source = self.owners.get(&owner).map_or("借用元", String::as_str);
                let why = if p.line == 0 {
                    format!("REPL に {label} の借用が残ります。借用した名前を使ってください")
                } else {
                    format!("{}行目で {label} の借用を使います", p.line)
                };
                if kind == "E_EXCLUSIVE" {
                    return Err(at.error(
                        "E_BORROW",
                        format!("{why}。可変借用の最後の使用後に {source} を読んでください"),
                    ));
                }
                return Err(at.error(
                    kind,
                    format!("{why}。{source} の変更や移動は最後の使用後に行ってください"),
                ));
            }
        }
        Ok(())
    }
}

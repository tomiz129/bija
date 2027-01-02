//! Resolve declarations before checking bodies so forward references keep stable indices.
use super::{
    Binding, Code, Compiler, Deferred, Environment, HashMap, Instruction, Layout, Mode, Pass,
    Program, Result, Signature, Type, Value, builtin, constant, function_key, lifetimes, modules,
    parameters,
};

pub(super) fn compile_pass(
    module: &crate::parser::Module<'_>,
    mut env: Environment,
    mut signatures: HashMap<String, Signature>,
) -> Result<Program> {
    for (name, ty) in &module.aliases {
        env.aliases.insert(name.text.into(), ty.clone());
    }
    let ast = &module.functions;
    let base = env.layouts.len();
    let function_base = env.offset + signatures.len();
    for def in &module.structs {
        if builtin(def.name.text)
            || signatures.contains_key(def.name.text)
            || env.constants.contains_key(def.name.text)
        {
            return Err(def
                .name
                .pos
                .error("E_DUP", "構造体名が既存の名前と重複しています"));
        }
        env.layouts.push(Layout {
            destructor: None,
            instance: def.instance.clone(),
            hidden: vec![],
            has_view: false,
            name: def
                .generated
                .clone()
                .unwrap_or_else(|| def.name.text.into()),
            fields: vec![],
            variants: vec![],
        });
    }
    for (idx, f) in ast.iter().enumerate() {
        if let Some(owner) = f.owner
            && f.name.text == "drop"
        {
            if f.public
                || f.params.len() != 1
                || f.params[0].pass != Pass::Mut
                || f.result != Type::Unit
            {
                return Err(f.name.pos.error(
                    "E_DROP",
                    "破棄処理は fn drop(self!): の形で定義してください",
                ));
            }
            let id = env.layouts[base..]
                .iter()
                .position(|l| l.name == owner)
                .unwrap();
            env.layouts[base + id].destructor = Some(function_base + idx);
        }
    }
    for global in &module.constants {
        let name = global.name;
        let value = constant(&env, &global.value, global.annotation)?;
        if let Some(ty) = global.annotation {
            ty.require(value.ty(), global.value.at)?
        }
        if builtin(name.text)
            || module.structs.iter().any(|d| d.name.text == name.text)
            || env.constants.insert(name.text.into(), value).is_some()
        {
            return Err(name.pos.error("E_DUP", "ファイル定数名が重複しています"));
        }
    }
    // A by-value field cycle would require an infinitely large value.
    fn visit(
        base: usize,
        order: &mut Vec<usize>,
        id: usize,
        defs: &[crate::parser::Struct],
        state: &mut [u8],
        depth: usize,
    ) -> Result<()> {
        if depth > 128 {
            return Err(defs[id]
                .name
                .pos
                .error("E_TYPE", "構造体の入れ子が深すぎます"));
        }
        if state[id] == 2 {
            return Ok(());
        }
        state[id] = 1;
        for field in defs[id]
            .fields
            .iter()
            .chain(defs[id].variants.iter().flat_map(|(_, p)| p))
        {
            if let Type::Struct(index) | Type::Sequence(crate::Element::Struct(index), Some(_)) =
                field.ty
                && index >= base
            {
                let next = index - base;
                if state[next] == 1 {
                    return Err(field
                        .name
                        .pos
                        .error("E_TYPE", "構造体または列挙型が直接循環しています。再帰部分に Box{T} を使ってください"));
                }
                visit(base, order, next, defs, state, depth + 1)?;
            }
        }
        state[id] = 2;
        order.push(id);
        Ok(())
    }
    let mut order = vec![];
    let mut state = vec![0; module.structs.len()];
    for id in 0..module.structs.len() {
        visit(base, &mut order, id, &module.structs, &mut state, 0)?
    }

    let mut glue = vec![];
    for id in order {
        let def = &module.structs[id];
        for (name, payload) in &def.variants {
            if env.layouts[base + id]
                .variants
                .iter()
                .any(|(n, _)| n == name.text)
            {
                return Err(name.pos.error("E_DUP", "列挙型の候補が重複しています"));
            }
            if payload.iter().any(|p| p.default.is_some()) {
                return Err(name
                    .pos
                    .error("E_DEFAULT", "列挙型の候補に既定値は指定できません"));
            }
            let params = parameters(&env, payload, false)?;
            env.layouts[base + id]
                .variants
                .push((name.text.into(), params));
        }
        env.layouts[base + id].fields = parameters(&env, &def.fields, false)?;
        if env.layouts[base + id].name.starts_with('(')
            && def
                .fields
                .iter()
                .any(|p| env.carries_view(p.ty) || p.ty == Type::Unit)
        {
            return Err(def.name.pos.error(
                "E_TUPLE",
                "タプルには所有値またはコピー可能な基本型を指定してください",
            ));
        }
        let layout = &env.layouts[base + id];
        env.layouts[base + id].has_view = layout
            .fields
            .iter()
            .chain(layout.variants.iter().flat_map(|(_, v)| v))
            .any(|p| env.carries_view(p.ty));
        if let Some(code) = env.drop_fields(base + id, def.name.pos)? {
            env.layouts[base + id].destructor = Some(function_base + ast.len() + glue.len());
            glue.push(code);
        }
        if def.generated.is_none() {
            env.constructors.insert(def.name.text.into(), base + id);
        }
    }

    for (id, def) in module.structs.iter().enumerate() {
        if matches!(
            env.layouts[base + id].instance,
            Some(crate::parser::Instance::Boxed(_))
        ) {
            env.allocation(def.name.pos)?;
        }
        if env.layouts[base + id].destructor.is_some() && env.layouts[base + id].has_view {
            return Err(def
                .name
                .pos
                .error("E_DROP", "借用を含む構造体に drop は定義できません"));
        }
    }
    modules::check_api(module, &env, base)?;
    for (index, f) in ast.iter().enumerate() {
        if f.owner.is_some()
            && f.params[0].pass == Pass::Own
            && env.destructor(f.params[0].ty).is_some()
        {
            return Err(f.name.pos.error(
                "E_DROP",
                "破棄処理のある型は self または self! で受けてください",
            ));
        }
        let sig = Signature {
            named_only: f.named_only,
            restricted: f.restricted,
            path: None,
            sources: lifetimes::contract(f, &env)?,
            index: function_base + index,
            result: f.result,
            params: parameters(&env, &f.params, true)?,
        };
        let key = function_key(f);
        if key == "main"
            && (sig.result != Type::Unit || sig.params.iter().any(|p| p.default.is_none()))
        {
            return Err(f.name.pos.error("E_MAIN", "main は必須引数なしで Unit を返してください。Result は main の中で match してください"));
        }
        if let Some(owner) = f.owner
            && env.layouts[env.constructors[owner]]
                .fields
                .iter()
                .any(|p| p.name == f.name.text)
        {
            return Err(f
                .name
                .pos
                .error("E_DUP", "フィールド名とメソッド名が重複しています"));
        }
        if builtin(&key)
            || env.constants.contains_key(&key)
            || env.constructors.contains_key(&key)
            || signatures.insert(key, sig).is_some()
        {
            return Err(f.name.pos.error("E_DUP", "関数名が重複しています"));
        }
    }
    if let Some(factory) = &module.factory {
        factory.check_interfaces(|interface,ty,at|{
            for method in &interface.methods{
                let key=format!("{}.{}",env.type_name(ty),method.name);
                let signature=signatures.get(&key).or_else(||match ty{
                    Type::Struct(id)=>env.imported_methods.get(&id)?.get(&method.name),
                    _=>None
                });
                let matches=signature.is_some_and(|sig|{
                    sig.named_only == method.named_only && sig.result==method.result && sig.params.len()==method.params.len()+1
                    && sig.params[0].ty==ty && sig.params[0].pass==method.receiver
                    && sig.params[1..].iter().zip(&method.params).all(|(p,(label,pass,ty))|p.name==*label && p.pass==*pass && p.ty==*ty)
                });
                if !matches{return Err(at.error("E_CONSTRAINT",format!("{} の条件を満たす {} が必要です。named の有無、引数名、借用方法、型を確認してください",interface.name,key)));}
            }
            Ok(())
        })?;
    }
    let mut functions: Vec<Option<Code>> = (0..ast.len()).map(|_| None).collect();
    let mut pending: Vec<_> = (0..ast.len()).collect();
    // A call can precede its declaration. Defer only functions whose callees
    // still have an unknown return origin. Explicit contracts break cycles.
    while !pending.is_empty() {
        let count = pending.len();
        let mut pending_error = None;
        let mut retry = vec![];
        for i in pending {
            let f = &ast[i];
            match compile_body(f, &env, &signatures, module.factory.as_ref()) {
                Err(e) if e.code == "E_INFER_FROM" => {
                    retry.push(i);
                    pending_error = Some(e);
                }
                Err(e) => return Err(e),
                Ok((code, roots, path)) => {
                    let signature = signatures.get_mut(&function_key(f)).unwrap();
                    lifetimes::verify(f, signature, roots)?;
                    signature.path = path;
                    functions[i] = Some(code);
                }
            }
        }
        if retry.len() == count {
            return Err(pending_error.unwrap());
        }
        pending = retry;
    }
    // Generated destructors have code indices but no source-level name.
    env.offset += glue.len();
    Ok(Program {
        files: vec![],
        env,
        signatures,
        functions: functions.into_iter().flatten().chain(glue).collect(),
    })
}
type CompiledBody = (Code, Vec<usize>, Option<Vec<usize>>);
fn compile_body(
    f: &crate::parser::Function<'_>,
    env: &Environment,
    signatures: &HashMap<String, Signature>,
    factory: Option<&crate::parser::Factory<'_>>,
) -> Result<CompiledBody> {
    let mut locals = HashMap::new();
    for (slot, param) in f.params.iter().enumerate() {
        let name = param.name;
        let b = Binding {
            roots: vec![],
            slot,
            ty: param.ty,
            mode: match param.pass {
                Pass::Read => Mode::Param,
                Pass::Mut => Mode::MutableParam,
                Pass::Own => Mode::OwnedParam,
                Pass::OwnMut => Mode::Var,
            },
            constant: None,
        };
        if env.constants.contains_key(name.text) || locals.insert(name.text.to_owned(), b).is_some()
        {
            return Err(name.pos.error("E_DUP", "引数名が重複しています"));
        }
    }
    let code = Code {
        audit: vec![],
        hints: vec![],
        warnings: vec![],
        at: f.name.pos,
        params: f
            .params
            .iter()
            .zip(&signatures[&function_key(f)].params)
            .map(|(p, info)| (p.name.pos, p.ty, info.default.clone()))
            .collect(),
        slots: f.params.len(),
        ops: vec![],
    };
    let mut c = Compiler {
        loops: vec![],
        resource_target: None,
        cleanups: vec![],
        current_name: function_key(f),
        permission: None,
        cleaning: false,
        import_instances: Default::default(),
        loans: vec![],
        borrows: Default::default(),
        generic: !f.specialization.is_empty(),
        inference: factory.map(|factory| (factory, signatures[&function_key(f)].index)),
        env,
        signatures,
        locals,
        code,
        result: f.result,
    };
    for (i, p) in f.params.iter().enumerate() {
        if matches!(p.pass, Pass::Own | Pass::OwnMut)
            && let Some(dtor) = env.destructor(p.ty)
        {
            c.cleanups.push(Deferred::Destructor(i, dtor));
        }
    }
    if !c.block(&f.body)? {
        c.cleanup(0)?;
        env.require(f.result, Type::Unit, f.name.pos)?;
        c.emit(Instruction::Push(Value::Unit));
        c.emit(Instruction::Return);
    }
    c.borrows.check(&c.code, &[])?;
    c.code.verify(&[], &[])?;
    c.borrows.lower_aliases(&mut c.code);
    Ok((c.code, c.borrows.returned, c.borrows.return_path))
}

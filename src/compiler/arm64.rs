// Freestanding subset for the single-core AArch64 virt board. Only emit
// instructions whose full semantics are supported by this target.
use super::{Instruction::*, Profile, Program, build::Scratch};
use crate::{Op, Type, Value};
use std::{
    fmt::Write,
    fs,
    io::{self, Write as IoWrite},
    path::Path,
    process::Command,
};

fn literal(v: &Value) -> Option<String> {
    Some(match v {
        Value::Int(n) => format!("number((Int){}ULL)", *n as u64),
        Value::Byte(n) => format!("narrow({n},BYTE)"),
        Value::U32(n) => format!("narrow({n}ULL,WORD)"),
        Value::U64(n) => format!("narrow({n}ULL,WIDE)"),
        Value::Bool(b) => format!("boolean({})", u8::from(*b)),
        Value::Unit => "number(0)".into(),
        Value::Literal(t) => {
            let raw = t
                .as_str()
                .bytes()
                .map(|b| format!("\\x{b:02x}"))
                .collect::<String>();
            format!(
                "(Value){{{},(const unsigned char*)\"{raw}\",TEXT}}",
                t.as_str().len()
            )
        }
        _ => return None,
    })
}

fn operation(op: Op) -> &'static str {
    use Op::*;
    match op {
        Add => "number(add(a.n,b.n))",
        Sub => "number(sub(a.n,b.n))",
        Mul => "number(mul(a.n,b.n))",
        Div => "number(divide(a.n,b.n,0))",
        Rem => "number(divide(a.n,b.n,1))",
        Pow => "number(power(a.n,b.n))",
        Eq => "boolean(equal(a,b))",
        Ne => "boolean(!equal(a,b))",
        Lt => "boolean(a.n<b.n)",
        Gt => "boolean(a.n>b.n)",
        Le => "boolean(a.n<=b.n)",
        Ge => "boolean(a.n>=b.n)",
        BitAnd => "number(a.n&b.n)",
        BitOr => "number(a.n|b.n)",
        Xor => "number(a.n^b.n)",
        Shl => "number(shift(a.n,b.n,0))",
        Shr => "number(shift(a.n,b.n,1))",
        And | Or => unreachable!("short circuit branches"),
    }
}
fn run(cmd: &mut Command) -> io::Result<String> {
    let out = cmd
        .output()
        .map_err(|e| io::Error::other(format!("{cmd:?}: {e}")))?;
    if !out.status.success() {
        return Err(io::Error::other(
            String::from_utf8_lossy(&out.stderr).into_owned(),
        ));
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().into())
}

impl Program {
    fn board_source(&self) -> io::Result<String> {
        if self.env.profile != Profile::System {
            return Err(io::Error::other("System の検査が必要です"));
        }
        let entry = self
            .function_index("main")
            .ok_or_else(|| io::Error::other("main が必要です"))?;
        let mut body = include_str!("arm64/runtime.c").to_owned();
        for i in 0..self.functions.len() {
            writeln!(body, "static Value f{i}(unsigned,unsigned);").unwrap();
        }
        for (i, f) in self.functions.iter().enumerate() {
            let unsupported = || {
                io::Error::other(format!(
                    "{}行目の関数に virt 未対応の型または処理があります",
                    f.at.line
                ))
            };
            if f.params.iter().any(|(_, ty, _)| {
                !matches!(
                    ty,
                    Type::Int | Type::Bool | Type::Byte | Type::U32 | Type::U64
                )
            }) {
                return Err(unsupported());
            }
            // Every stack-growing operation pushes at most one cell. Check
            // the worst case before computing a pointer into static memory.
            let limit = 8192usize
                .checked_sub(f.slots + f.ops.len() + 1)
                .ok_or_else(unsupported)?;
            writeln!(
                body,
                "static Value f{i}(unsigned base,unsigned depth){{
                if(base>{limit} || depth>=256) stop(\"R_STACK\");
                Value *s=cells+base; unsigned sp={};",
                f.slots
            )
            .unwrap();
            for (pc, op) in f.ops.iter().enumerate() {
                let line=match op {
                    Push(v)=>format!("s[sp++]={};",literal(v).ok_or_else(unsupported)?),
                    Load(slot,_)|Take(slot,_)=>format!("s[sp++]=s[{slot}];"),
                    Update(slot,path,_) if path.is_empty()=>format!("s[{slot}]=s[--sp];"),
                    Store(slot)|Init(slot,_)=>format!("s[{slot}]=s[--sp];"),
                    Uninit(_)|Release(..)=>String::new(),
                    Drop=>"--sp;".into(),
                    Swap(a,b)=>format!("Value t=s[sp-{a}]; s[sp-{a}]=s[sp-{b}]; s[sp-{b}]=t;"),
                    Jump(j)=>format!("goto L{j};"),
                    Unless(j)=>format!("if(!s[--sp].n)goto L{j};"),
                    ShortCircuit(v,j)=>format!("if(s[sp-1].n=={})goto L{j}; --sp;",u8::from(*v)),
                    Apply(op,_)=>format!("Value b=s[--sp],a=s[sp-1];s[sp-1]=a.tag>=BYTE ? unsigned_op(OP_{op:?},a,b) : {};",operation(*op)),
                    Cast(ty,_)=>{
                        let tag=match ty { Type::Int=>"NUMBER",Type::U32=>"WORD",Type::U64=>"WIDE",Type::Byte=>"BYTE",_=>return Err(unsupported()) };
                        format!("s[sp-1]=convert_number(s[sp-1],{tag});")
                    }
                    Mmio(false,_)=>"if(s[sp-1].n!=0x09000018) stop(\"R_MMIO\");s[sp-1]=narrow(*(volatile unsigned*)0x09000018,WORD);".into(),
                    Mmio(true,_)=>"if(s[sp-2].n!=0x09000000) stop(\"R_MMIO\");*(volatile unsigned*)0x09000000=(unsigned)s[sp-1].n;sp--;s[sp-1]=number(0);".into(),
                    RangeStart(slot,_,end)=>format!("sp-=3;Value *r=s+{slot};for(int k=0;k<3;k++)r[k]=s[sp+k];
                        if(!r[2].n)stop(\"R_RANGE\");if(r[2].n>0?r[0].n>r[1].n:r[0].n<r[1].n)goto L{end};"),
                    RangeNext(slot,j)=>format!("Value *r=s+{slot};Int n;if(!__builtin_add_overflow(r[0].n,r[2].n,&n)&&(r[2].n>0?n<=r[1].n:n>=r[1].n)){{r[0].n=n;goto L{j};}}"),
                    Call(target,writes,_)=>{
                        let mut line=format!("sp-={}; Value result=f{target}(base+sp,depth+1);",self.functions[*target].params.len());
                        for w in writes {
                            if !w.path.is_empty(){return Err(unsupported());}
                            write!(line,"s[{}]=s[sp+{}];",w.slot,w.param).unwrap();
                        }
                        line.push_str("s[sp++]=result;");line
                    }
                    Print=>"print_value(s[sp-1]);s[sp-1]=number(0);".into(),
                    Return=>"return s[--sp];".into(),
                    _=>return Err(unsupported()),
                };
                writeln!(body, "L{pc}:{{{line}}}").unwrap();
            }
            writeln!(body, "L{}:stop(\"R_CONTROL\");}}", f.ops.len()).unwrap();
        }
        body.push_str("void bija_main(void){\n");
        for (i, (_, _, default)) in self.functions[entry].params.iter().enumerate() {
            let init = default
                .as_ref()
                .and_then(literal)
                .ok_or_else(|| io::Error::other("main の引数を初期化できません"))?;
            writeln!(body, "cells[{i}]={init};").unwrap();
        }
        writeln!(body, "f{entry}(0,0);}}").unwrap();
        Ok(body)
    }
    /// Produce a raw image only. Building never starts a board or emulator.
    pub fn build_virt(&self, output: &Path) -> io::Result<()> {
        if output.try_exists()? {
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                "出力先が既に存在します",
            ));
        }
        let source = self.board_source()?;
        let scratch = Scratch::new()?;
        let dir = &scratch.0;
        fs::write(dir.join("program.c"), source)?;
        fs::write(dir.join("start.S"), include_str!("arm64/start.S"))?;
        fs::write(dir.join("virt.ld"), include_str!("arm64/virt.ld"))?;
        run(Command::new("clang").current_dir(dir).args([
            "-target",
            "aarch64-none-elf",
            "-ffreestanding",
            "-mgeneral-regs-only",
            "-fno-stack-protector",
            "-O2",
            "-c",
            "start.S",
            "program.c",
        ]))?;
        let libdir = run(Command::new("rustc").args(["--print", "target-libdir"]))?;
        let linker = Path::new(&libdir)
            .parent()
            .ok_or_else(|| io::Error::other("rust-lld が見つかりません"))?
            .join("bin/rust-lld");
        run(Command::new(linker).current_dir(dir).args([
            "-flavor",
            "gnu",
            "-T",
            "virt.ld",
            "--oformat=binary",
            "start.o",
            "program.o",
            "-o",
            "image.bin",
        ]))?;
        let bytes = fs::read(dir.join("image.bin"))?;
        fs::File::create_new(output)?.write_all(&bytes)
    }
}

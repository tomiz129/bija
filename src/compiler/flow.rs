// Verify each affected slot along reachable bytecode edges, including loop
// back-edges. A slot declared inside a loop starts fresh on each iteration.
use super::{Code, Instruction::*, Result, Value};
use std::collections::BTreeSet;
#[derive(Clone, Copy, PartialEq)]
enum State {
    Empty,
    Ready,
    Moved,
}
use State::*;

impl Code {
    pub(super) fn verify(&self, previous: &[Value], moved: &[bool]) -> Result<()> {
        let mut tracked = BTreeSet::new();
        for op in &self.ops {
            if let Uninit(slot) | Init(slot, _) | Take(slot, _) = op {
                tracked.insert(*slot);
            }
        }
        for (slot, v) in previous.iter().enumerate() {
            if *v == Value::Unit {
                tracked.insert(slot);
            }
        }
        for slot in tracked {
            let initial = if moved.get(slot) == Some(&true) {
                Moved
            } else if previous
                .get(slot)
                .map_or(slot < self.params.len(), |v| *v != Value::Unit)
            {
                Ready
            } else {
                Empty
            };
            let mut seen = vec![[false; 3]; self.ops.len()];
            let mut pending = vec![(0, initial)];
            while let Some((pc, mut ready)) = pending.pop() {
                if std::mem::replace(&mut seen[pc][ready as usize], true) {
                    continue;
                }
                match self.ops[pc] {
                    Return => continue,
                    Jump(next) => {
                        pending.push((next, ready));
                        continue;
                    }
                    TakeLive(_, next)
                    | Each(_, next)
                    | Test(_, _, next)
                    | RangeStart(_, _, next)
                    | RangeNext(_, next)
                    | Unless(next)
                    | ShortCircuit(_, next) => pending.push((next, ready)),
                    Uninit(i) if i == slot => ready = Empty,
                    Release(lo, hi) if (lo..hi).contains(&slot) => ready = Empty,
                    Store(i) if i == slot => ready = Ready,
                    Init(i, at) if i == slot => {
                        if ready != Empty {
                            return Err(at.error(
                                "E_ASSIGN",
                                "let は一度だけ初期化できます。再代入には var を使ってください",
                            ));
                        }
                        ready = Ready;
                    }
                    Load(i, at) | Take(i, at) | Update(i, _, at) if i == slot && ready == Moved => {
                        return Err(at.error("E_MOVED", "所有権を移動した値は再利用できません"));
                    }
                    Load(i, at) | Take(i, at) | Update(i, _, at) if i == slot && ready == Empty => {
                        return Err(at.error("E_INIT", "使用前にすべての経路で初期化してください"));
                    }
                    Take(i, _) if i == slot => ready = Moved,
                    _ => {}
                }
                pending.push((pc + 1, ready));
            }
        }
        Ok(())
    }
}

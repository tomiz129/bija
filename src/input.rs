use std::io::BufRead;

pub(super) enum Record {
    Line(String),
    Row(Vec<String>),
}

#[derive(PartialEq)]
enum State {
    Start,
    Plain,
    Quoted,
    Closed,
}

// Retain line endings inside quotes, including CRLF. Only a terminator
// outside quotes ends a record. Empty input and one empty line differ.
pub(super) fn read(input: &mut dyn BufRead, csv: bool) -> Result<Option<Record>, String> {
    use State::*;
    let mut line = String::new();
    let mut fields = vec![];
    let mut field = String::new();
    let mut state = Start;
    loop {
        line.clear();
        if input
            .read_line(&mut line)
            .map_err(|err| format!("UTF-8 の入力を読み取れません　{err}"))?
            == 0
        {
            return if state == Quoted {
                Err("CSV の引用符が閉じていません".into())
            } else {
                Ok(None)
            };
        }
        let body = line
            .strip_suffix('\n')
            .map(|s| s.strip_suffix('\r').unwrap_or(s))
            .unwrap_or(&line);
        if !csv {
            return Ok(Some(Record::Line(body.into())));
        }
        for c in body.chars() {
            match (state, c) {
                (Quoted, '"') => state = Closed,
                (Quoted, c) => {
                    field.push(c);
                    state = Quoted;
                }
                (_, ',') => {
                    fields.push(std::mem::take(&mut field));
                    state = Start;
                }
                (Start, '"') => state = Quoted,
                (Closed, '"') => {
                    field.push('"');
                    state = Quoted;
                }
                (Closed, _) => return Err("CSV の閉じ引用符の後には区切りが必要です".into()),
                (Plain, '"') => return Err("CSV の引用符は項目の先頭に書いてください".into()),
                (_, c) => {
                    field.push(c);
                    state = Plain;
                }
            }
        }
        if state != Quoted {
            fields.push(field);
            return Ok(Some(Record::Row(fields)));
        }
        field.push_str(&line[body.len()..]);
    }
}

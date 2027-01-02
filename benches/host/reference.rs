use std::hint::black_box;

fn fib(n: i64) -> i64 {
    if n <= 1 {
        return n;
    }
    fib(n - 1) + fib(n - 2)
}

fn main() {
    let mut total = 0i64;
    match std::env::args().nth(1).as_deref() {
        Some("fib") => total = fib(black_box(35)),
        Some("modulo") => {
            for i in 0..100_000_000i64 {
                total += i % 7;
            }
        }
        Some("list") => {
            let data = black_box(vec![2i64, 7, 1, 8, 2, 8, 1, 8]);
            for i in 0..20_000_000i64 {
                total += data[(i % 8) as usize];
            }
        }
        Some("text") => {
            let labels = black_box(
                vec!["  apple ", " 東京 ", " x", "blue "]
                    .into_iter()
                    .map(String::from)
                    .collect::<Vec<_>>(),
            );
            for i in 0..1_000_000i64 {
                total += labels[(i % 4) as usize].trim().len() as i64;
            }
        }
        Some("point") => {
            struct Point {
                x: i64,
                y: i64,
            }
            fn score(p: &Point, factor: i64) -> i64 {
                p.x * factor + p.y
            }
            let p = black_box(Point { x: 3, y: 4 });
            for i in 0..1_000_000i64 {
                total += score(&p, i % 7);
            }
        }
        Some("format") => {
            for i in 0..1_000_000i64 {
                total += format!("item-{i}").len() as i64;
            }
        }
        Some("reuse") => {
            use std::fmt::Write;
            let mut buf = String::new();
            for i in 0..1_000_000i64 {
                buf.clear();
                write!(buf, "item-{i}").unwrap();
                total += buf.len() as i64;
            }
        }
        _ => panic!("unknown benchmark"),
    }
    println!("{total}");
}

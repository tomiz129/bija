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
        _ => panic!("expected fib, modulo or list"),
    }
    println!("{total}");
}

use std::hint::black_box;

fn is_prime(n: i64) -> bool {
    if n < 2 {
        return false;
    }
    let mut d = 2;
    while d * d <= n {
        if n % d == 0 {
            return false;
        }
        d += 1;
    }
    true
}

fn main() {
    let limit = black_box(5_000_000i64);
    let mut count = 0;
    for n in 0..limit {
        if is_prime(n) {
            count += 1;
        }
    }
    println!("{}", count);
}

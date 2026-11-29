use std::hint::black_box;

fn main() {
    let n = black_box(2_000_000i64);
    let xs: Vec<f64> = (0..n).map(|i| ((i * 7919 % 1000) as f64) * 0.5).collect();
    let big: Vec<f64> = xs.iter().copied().filter(|&x| x > 100.0).collect();
    let scaled: Vec<f64> = big.iter().map(|&x| x * 2.0).collect();
    let mut sorted = scaled.clone();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let len = scaled.len();
    let sum: f64 = scaled.iter().sum();
    let mean = sum / len as f64;
    println!("{}", len);
    println!("{}", sum as i64);
    println!("{}", mean as i64);
    println!("{}", sorted[0] as i64);
    println!("{}", sorted[len / 2] as i64);
    println!("{}", sorted[len - 1] as i64);
}

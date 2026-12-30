//! Single-threaded, warm conversion and JSON timing. Includes all locales,
//! both directions and all the supported forms in the checked-in fixtures.
use numera::*;
use std::hint::black_box;
use std::time::{Duration, Instant};

#[path = "../tests/support/reference.rs"]
mod reference;

fn normal() -> Vec<Request> {
    reference::cases().into_iter().map(|(r, ..)| r).collect()
}

fn large() -> Vec<Request> {
    let mut cases = Vec::new();
    for &l in Locale::ALL {
        if !forms(Kind::Integer, l, Direction::Render).contains(&Form::Digits)
            || !forms(Kind::Integer, l, Direction::Parse).contains(&Form::Digits)
            || !forms(Kind::Expression, l, Direction::Render).contains(&Form::Evaluate)
        {
            continue;
        }
        let mut r = Request::new("98765432".repeat(limits::DIGITS / 8), l, Kind::Integer);
        r.form = Form::Digits;
        let Outcome::Complete(a) = convert(&r).unwrap() else {
            panic!()
        };
        cases.push(r.clone());
        r.direction = Direction::Parse;
        r.input = a.text.into();
        cases.push(r);
        let mut q = Request::new(format!("({}/3)^2", "7".repeat(600)), l, Kind::Expression);
        q.form = Form::Evaluate;
        cases.push(q);
    }
    cases
}

fn sample<T>(name: &str, cases: &[T], repetitions: usize, mut run: impl FnMut(&T)) -> Duration {
    for q in cases {
        run(black_box(q));
    }
    let count = cases.len() * repetitions;
    let mut nanos = Vec::with_capacity(count);
    let start = Instant::now();
    for _ in 0..repetitions {
        for q in cases {
            let time = Instant::now();
            run(black_box(q));
            nanos.push(time.elapsed().as_nanos());
        }
    }
    let elapsed = start.elapsed();
    nanos.sort_unstable();
    let percentile = |p: usize| nanos[(count * p).div_ceil(100) - 1];
    let us = |p| percentile(p) as f64 / 1000.;
    println!(
        "{name:15} {count:6}  {:8.2} {:8.2} {:8.2} {:10.0}",
        us(50),
        us(95),
        us(99),
        count as f64 / elapsed.as_secs_f64()
    );
    Duration::from_nanos(percentile(99) as u64)
}

fn main() {
    println!(
        "rules {RULES_VERSION} · {}-{} · microseconds",
        std::env::consts::ARCH,
        std::env::consts::OS
    );
    println!("profile          count       p50      p95      p99      req/s");
    let cases = normal();
    let bytes = cases
        .iter()
        .map(|r| serde_json::to_vec(r).unwrap())
        .collect::<Vec<_>>();
    let core = |r: &Request| {
        let Outcome::Complete(data) = convert(r).unwrap() else {
            panic!()
        };
        black_box(data);
    };
    let p99 = sample("core", &cases, 200, core);
    sample("json", &bytes, 200, |s| {
        let response = convert_json(s);
        assert!(matches!(response, Response::Outcome(Outcome::Complete(_))));
        black_box(serde_json::to_vec(&response).unwrap());
    });
    sample("large", &large(), 500, core);
    assert!(
        p99 < Duration::from_millis(20),
        "Core p99 exceeded the goal"
    );
}

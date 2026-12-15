//! Date & time helpers for the seed language, expanded at parse time into
//! plain arithmetic (`+ - * /`, `floor`, `if`). They add **no** capability:
//! a cell that uses them compiles to the same six-import UI fence, and the
//! only clock is `now()`, which reads the host-written collection slot
//! `ld(4094.0)` — so a cell stays deterministic: same inputs, same output.
//!
//! Units (all f64, like every value in the language):
//! * a **date** is a day number — days since 1970-01-01 in the host's local
//!   time zone (seed: Asia/Taipei). `date(2026, 12, 25)`, `today()`.
//!   Add or subtract days with `+` / `-`; the gap between two dates is `b - a`.
//! * a **time** is milliseconds — `now()` is local epoch ms; `time(18, 0)` is
//!   ms since midnight. `hour(t)` / `minute(t)` accept either.
//!
//! Civil-calendar arithmetic follows H. Hinnant's `days_from_civil` /
//! `civil_from_days` (proleptic Gregorian, valid for any year).

use crate::parser::{BinOp, Expr, Program, Stmt};

/// The host slot `now()` reads: local epoch milliseconds, written by the host
/// before each run (next to `ld(4095.0)`, the per-run random number).
pub const NOW_SLOT: f64 = 4094.0;
const DAY_MS: f64 = 86_400_000.0;

/// Name, arity, one-line meaning — the list a prompt or an error can quote.
pub const DATE_FNS: [(&str, usize, &str); 11] = [
    ("now", 0, "local time now, in ms (host clock; same value for the whole run)"),
    ("today", 0, "today's date as a day number"),
    ("date", 3, "date(y, m, d) → day number"),
    ("year", 1, "year of a day number"),
    ("month", 1, "month 1..12 of a day number"),
    ("day", 1, "day of month 1..31 of a day number"),
    ("weekday", 1, "0 = Sunday … 6 = Saturday"),
    ("time", 2, "time(h, m) → ms since midnight"),
    ("hour", 1, "hour 0..23 of a time (ms) or of now()"),
    ("minute", 1, "minute 0..59 of a time (ms) or of now()"),
    ("minutes_until", 2, "minutes_until(now(), time(18, 0)) → minutes from a time of day to a later one (wraps past midnight)"),
];

fn n(v: f64) -> Expr {
    Expr::Num(v)
}
fn b(l: Expr, op: BinOp, r: Expr) -> Expr {
    Expr::Binary(Box::new(l), op, Box::new(r))
}
fn add(l: Expr, r: Expr) -> Expr {
    b(l, BinOp::Add, r)
}
fn sub(l: Expr, r: Expr) -> Expr {
    b(l, BinOp::Sub, r)
}
fn mul(l: Expr, r: Expr) -> Expr {
    b(l, BinOp::Mul, r)
}
fn div(l: Expr, r: Expr) -> Expr {
    b(l, BinOp::Div, r)
}
fn floor(e: Expr) -> Expr {
    Expr::Call("floor".into(), vec![e])
}
fn fdiv(l: Expr, r: f64) -> Expr {
    floor(div(l, n(r)))
}
/// Floored modulo (always in 0..m for m > 0), unlike `%` (truncating).
fn fmod(x: Expr, m: f64) -> Expr {
    sub(x.clone(), mul(n(m), fdiv(x, m)))
}
fn iff(c: Expr, a: Expr, e: Expr) -> Expr {
    Expr::If(Box::new(c), Box::new(a), Box::new(e))
}

fn days_from_civil(y: Expr, m: Expr, d: Expr) -> Expr {
    // y' = y - (m <= 2)
    let yy = sub(y, b(m.clone(), BinOp::Le, n(2.0)));
    let era = fdiv(yy.clone(), 400.0);
    let yoe = sub(yy, mul(era.clone(), n(400.0)));
    // mp = (m + 9) mod 12
    let mp = fmod(add(m, n(9.0)), 12.0);
    let doy = sub(add(fdiv(add(mul(n(153.0), mp), n(2.0)), 5.0), d), n(1.0));
    let doe = add(
        sub(add(mul(yoe.clone(), n(365.0)), fdiv(yoe.clone(), 4.0)), fdiv(yoe, 100.0)),
        doy,
    );
    sub(add(mul(era, n(146_097.0)), doe), n(719_468.0))
}

/// (year, month, day) of day number `z`, as three expressions.
fn civil_parts(z: &Expr) -> (Expr, Expr, Expr) {
    let z = add(floor(z.clone()), n(719_468.0));
    let era = fdiv(z.clone(), 146_097.0);
    let doe = sub(z, mul(era.clone(), n(146_097.0)));
    let yoe = fdiv(
        sub(
            add(sub(doe.clone(), fdiv(doe.clone(), 1460.0)), fdiv(doe.clone(), 36_524.0)),
            fdiv(doe.clone(), 146_096.0),
        ),
        365.0,
    );
    let doy = sub(
        doe,
        sub(add(mul(n(365.0), yoe.clone()), fdiv(yoe.clone(), 4.0)), fdiv(yoe.clone(), 100.0)),
    );
    let mp = fdiv(add(mul(n(5.0), doy.clone()), n(2.0)), 153.0);
    let day = add(sub(doy, fdiv(add(mul(n(153.0), mp.clone()), n(2.0)), 5.0)), n(1.0));
    let month = iff(b(mp.clone(), BinOp::Lt, n(10.0)), add(mp.clone(), n(3.0)), sub(mp, n(9.0)));
    let year = add(add(yoe, mul(era, n(400.0))), b(month.clone(), BinOp::Le, n(2.0)));
    (year, month, day)
}

fn ms_of_day(t: Expr) -> Expr {
    fmod(t, DAY_MS)
}

/// Expansion of one date call, or `None` when `name` is not a date helper.
/// Arity is checked by the caller against [`DATE_FNS`].
fn expand_call(name: &str, a: &[Expr]) -> Option<Expr> {
    let now = || Expr::Call("ld".into(), vec![n(NOW_SLOT)]);
    Some(match name {
        "now" => now(),
        "today" => fdiv(now(), DAY_MS),
        "date" => days_from_civil(a[0].clone(), a[1].clone(), a[2].clone()),
        "year" => civil_parts(&a[0]).0,
        "month" => civil_parts(&a[0]).1,
        "day" => civil_parts(&a[0]).2,
        "weekday" => fmod(add(floor(a[0].clone()), n(4.0)), 7.0), // 1970-01-01 was a Thursday
        "time" => mul(add(mul(a[0].clone(), n(60.0)), a[1].clone()), n(60_000.0)),
        "hour" => fdiv(ms_of_day(a[0].clone()), 3_600_000.0),
        "minute" => fmod(fdiv(ms_of_day(a[0].clone()), 60_000.0), 60.0),
        "minutes_until" => fmod(
            fdiv(sub(ms_of_day(a[1].clone()), ms_of_day(a[0].clone())), 60_000.0),
            1440.0,
        ),
        _ => return None,
    })
}

fn arity_of(name: &str) -> Option<usize> {
    DATE_FNS.iter().find(|(n, _, _)| *n == name).map(|(_, k, _)| *k)
}

fn expr(e: &mut Expr) -> Result<(), String> {
    match e {
        Expr::Num(_) | Expr::Var(_) => {}
        Expr::Binary(l, _, r) => {
            expr(l)?;
            expr(r)?;
        }
        Expr::If(c, a, b) => {
            expr(c)?;
            expr(a)?;
            expr(b)?;
        }
        Expr::Call(name, args) => {
            for a in args.iter_mut() {
                expr(a)?;
            }
            if let Some(k) = arity_of(name) {
                if args.len() != k {
                    let usage = DATE_FNS.iter().find(|(n, _, _)| n == name).map_or("", |(_, _, u)| u);
                    return Err(format!(
                        "'{name}' takes {k} argument(s), got {}\nhint: {name} — {usage}",
                        args.len()
                    ));
                }
                if let Some(x) = expand_call(name, args) {
                    *e = x;
                }
            }
        }
    }
    Ok(())
}

fn stmts(list: &mut [Stmt]) -> Result<(), String> {
    for s in list {
        match s {
            Stmt::Let(_, e) | Stmt::Assign(_, e) | Stmt::Require(e, _) => expr(e)?,
            Stmt::While(c, body) => {
                expr(c)?;
                stmts(body)?;
            }
            Stmt::If(c, t, el) => {
                expr(c)?;
                stmts(t)?;
                stmts(el)?;
            }
            Stmt::Call(_, args) => {
                for a in args {
                    expr(a)?;
                }
            }
        }
    }
    Ok(())
}

/// Rewrites every date-helper call in `prog` into arithmetic.
///
/// # Errors
/// A date helper called with the wrong number of arguments.
pub fn expand(prog: &mut Program) -> Result<(), String> {
    stmts(&mut prog.stmts)?;
    expr(&mut prog.ret)?;
    for (e, _) in &mut prog.ensures {
        expr(e)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Tiny reference evaluator (no host): enough to check the expansions.
    fn ev(e: &Expr, now_ms: f64) -> f64 {
        match e {
            Expr::Num(v) => *v,
            Expr::Var(_) => panic!("no vars in tests"),
            Expr::Binary(l, op, r) => {
                let (a, c) = (ev(l, now_ms), ev(r, now_ms));
                let t = |x: bool| if x { 1.0 } else { 0.0 };
                match op {
                    BinOp::Add => a + c,
                    BinOp::Sub => a - c,
                    BinOp::Mul => a * c,
                    BinOp::Div => a / c,
                    BinOp::Rem => a % c,
                    BinOp::Lt => t(a < c),
                    BinOp::Gt => t(a > c),
                    BinOp::Le => t(a <= c),
                    BinOp::Ge => t(a >= c),
                    #[allow(clippy::float_cmp)]
                    BinOp::EqEq => t(a == c),
                    #[allow(clippy::float_cmp)]
                    BinOp::Ne => t(a != c),
                }
            }
            Expr::If(c, a, b) => {
                if ev(c, now_ms) == 0.0 {
                    ev(b, now_ms)
                } else {
                    ev(a, now_ms)
                }
            }
            Expr::Call(name, args) => match name.as_str() {
                "floor" => ev(&args[0], now_ms).floor(),
                "ld" => now_ms,
                other => panic!("unexpected call {other}"),
            },
        }
    }
    fn call(name: &str, args: Vec<Expr>) -> f64 {
        let mut e = Expr::Call(name.into(), args);
        expr(&mut e).unwrap();
        ev(&e, 0.0)
    }

    #[test]
    fn known_dates_round_trip() {
        // (y, m, d, day number, weekday)
        let cases = [
            (1970.0, 1.0, 1.0, 0.0, 4.0),
            (2000.0, 2.0, 29.0, 11_016.0, 2.0),
            (2026.0, 12.0, 25.0, 20_812.0, 5.0),
            (1969.0, 12.0, 31.0, -1.0, 3.0),
            (2100.0, 3.0, 1.0, 47_541.0, 1.0),
        ];
        for (y, m, d, z, w) in cases {
            let got = call("date", vec![n(y), n(m), n(d)]);
            assert!((got - z).abs() < 1e-9, "date({y},{m},{d}) = {got}, want {z}");
            assert!((call("year", vec![n(z)]) - y).abs() < 1e-9, "year({z})");
            assert!((call("month", vec![n(z)]) - m).abs() < 1e-9, "month({z})");
            assert!((call("day", vec![n(z)]) - d).abs() < 1e-9, "day({z})");
            assert!((call("weekday", vec![n(z)]) - w).abs() < 1e-9, "weekday({z})");
        }
    }

    #[test]
    fn every_day_for_a_thousand_years_round_trips() {
        // property: date(year(z), month(z), day(z)) == z
        let mut z = -200_000.0;
        while z < 200_000.0 {
            let (y, m, d) = (call("year", vec![n(z)]), call("month", vec![n(z)]), call("day", vec![n(z)]));
            assert!((1.0..=12.0).contains(&m) && (1.0..=31.0).contains(&d), "z={z} m={m} d={d}");
            assert!((call("date", vec![n(y), n(m), n(d)]) - z).abs() < 1e-9, "z={z}");
            z += 97.0;
        }
    }

    #[test]
    fn clock_helpers() {
        let at = |h: f64, m: f64| 20_812.0 * DAY_MS + (h * 60.0 + m) * 60_000.0;
        let mut e = Expr::Call("hour".into(), vec![Expr::Call("now".into(), vec![])]);
        expr(&mut e).unwrap();
        assert!((ev(&e, at(17.0, 25.0)) - 17.0).abs() < 1e-9);
        let mut e = Expr::Call("minute".into(), vec![Expr::Call("now".into(), vec![])]);
        expr(&mut e).unwrap();
        assert!((ev(&e, at(17.0, 25.0)) - 25.0).abs() < 1e-9);
        let mut e = Expr::Call(
            "minutes_until".into(),
            vec![Expr::Call("now".into(), vec![]), Expr::Call("time".into(), vec![n(18.0), n(0.0)])],
        );
        expr(&mut e).unwrap();
        assert!((ev(&e, at(17.0, 25.0)) - 35.0).abs() < 1e-9, "35 min to 18:00");
        assert!((ev(&e, at(19.0, 0.0)) - 1380.0).abs() < 1e-9, "after 18:00 wraps to tomorrow");
    }

    #[test]
    fn wrong_arity_says_how_to_call_it() {
        let mut e = Expr::Call("date".into(), vec![n(2026.0)]);
        let err = expr(&mut e).unwrap_err();
        assert!(err.contains("takes 3 argument") && err.contains("date(y, m, d)"), "{err}");
    }
}

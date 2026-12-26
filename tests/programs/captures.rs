// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Eugenio BAYE

#![no_std]
static mut LOG: u64 = 7;
fn log(n: u64) {
    unsafe {
        LOG = LOG.wrapping_mul(1000003) ^ n;
    }
}
struct D(u64);
impl Drop for D {
    fn drop(&mut self) {
        log(self.0);
    }
}
struct S {
    a: D,
    b: (D, u32),
    c: u32,
}
fn mk(n: u64) -> S {
    S {
        a: D(n),
        b: (D(n + 1), 5),
        c: 6,
    }
}
fn run<F: FnOnce() -> R, R>(f: F) -> R {
    log(500);
    let r = f();
    log(501);
    r
}
fn run_mut<F: FnMut()>(mut f: F) {
    f();
    f();
}
fn get<'a>(s: &'a S) -> impl Fn() -> u32 + 'a {
    || s.b.1 + s.c
}
fn dynamic(f: &mut dyn FnMut(u64) -> u64) -> u64 {
    f(1) + f(2)
}
pub fn test() -> u64 {
    {
        let s = mk(10);
        let f = || {
            let x = s.a;
            log(x.0);
        };
        run(f);
        log(s.b.0 .0);
    }
    {
        let s = mk(20);
        run(move || log(s.b.1 as u64 + s.c as u64));
        log(s.a.0);
    }
    {
        let mut s = mk(30);
        {
            let mut g = || {
                s.c += 1;
                s.b.1 += 2;
            };
            g();
            g();
        }
        run_mut(|| s.c += 1);
        log(s.c as u64 * 10 + s.b.1 as u64);
    }
    {
        let s = mk(40);
        log(get(&s)() as u64);
        let h = get(&s);
        log(h() as u64 * 2);
    }
    {
        let s = mk(50);
        let r = &s;
        run(move || log(r.a.0));
    }
    {
        let s = mk(60);
        let k = run(|| {
            let S { a, .. } = s;
            a
        });
        log(k.0);
    }
    {
        let mut n = 0;
        log(dynamic(&mut |x| {
            n += x;
            n * 10
        }));
        log(n);
    }
    {
        let t = (D(70), D(71));
        let f = || {
            let g = || drop(t.0);
            g();
        };
        f();
        log(t.1 .0);
    }
    {
        let o = Some(D(80));
        let f = || match o {
            Some(d) => log(d.0),
            None => {}
        };
        f();
    }
    {
        let o = Some(D(81));
        let f = || match &o {
            Some(d) => log(d.0),
            None => {}
        };
        f();
        f();
    }
    {
        let mut o = Some(D(90));
        let mut f = || {
            if let Some(d) = &mut o {
                d.0 += 1;
            }
            o.take()
        };
        let x = f();
        log(x.is_some() as u64);
        let y = f();
        log(y.is_none() as u64);
    }
    {
        let (a, b) = (D(100), D(101));
        let f = move |c: bool| {
            if c {
                log(a.0)
            } else {
                log(b.0)
            }
        };
        f(true);
        f(false);
    }
    unsafe { LOG }
}

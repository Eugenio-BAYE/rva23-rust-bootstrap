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
struct Two {
    a: D,
    b: D,
    n: u32,
}
enum E {
    A(D, D),
    B { x: D },
    C,
}
fn mk(n: u64) -> D {
    log(n + 100);
    D(n)
}
fn take(d: D) {
    log(d.0 + 1000);
}
fn pass(d: D) -> D {
    d
}
fn cond(c: bool) {
    let x = mk(20);
    let y = mk(21);
    if c {
        take(x);
    }
    log(5);
    let _z = y;
}
fn early(n: u32) -> Option<D> {
    let a = mk(30);
    for i in 0..5 {
        let b = mk(31 + i);
        if i as u32 == n {
            return Some(b);
        }
        if i == 3 {
            continue;
        }
        let _c = mk(50 + i);
    }
    let r = None?;
    Some(r)
}
fn part(k: u32) -> D {
    let t = Two {
        a: mk(60),
        b: mk(61),
        n: k,
    };
    if t.n == 1 {
        return t.a;
    }
    if k == 2 {
        take(t.b);
    }
    mk(62)
}
fn en(e: E) -> u64 {
    match e {
        E::A(x, _) if x.0 == 1 => {
            take(x);
            1
        }
        E::A(_, y) => {
            take(y);
            2
        }
        E::B { x } => x.0,
        E::C => 9,
    }
}
fn letelse(o: Option<D>) -> u64 {
    let Some(d) = o else { return 77 };
    d.0
}
pub fn test() -> u64 {
    {
        let _a = mk(1);
        let _b = mk(2);
        mk(3);
        let _ = mk(4);
        let r = &mk(5);
        log(r.0);
    }
    let mut v = mk(6);
    v = mk(7);
    drop(v);
    v = mk(8);
    log(v.0);
    cond(true);
    cond(false);
    for i in 0..7 {
        if let Some(d) = early(i) {
            log(d.0);
        }
    }
    part(1);
    part(2);
    part(3);
    log(en(E::A(D(1), D(2))));
    log(en(E::A(D(3), D(4))));
    log(en(E::B { x: D(5) }));
    log(en(E::C));
    log(letelse(Some(D(70))) + letelse(None));
    let arr = [mk(80), mk(81), mk(82)];
    let [p, _, q] = arr;
    take(q);
    log(p.0);
    match mk(90).0 {
        90 => log(91),
        _ => {}
    }
    let f = {
        let d = mk(92);
        move || log(d.0)
    };
    f();
    f();
    let g = {
        let d = mk(93);
        move || take(d)
    };
    g();
    let x;
    let z = mk(95);
    if z.0 == 95 {
        x = mk(96);
    } else {
        return 0;
    }
    log(x.0);
    let mut w = Two {
        a: pass(mk(97)),
        b: mk(98),
        n: 0,
    };
    w.a = mk(99);
    let w2 = Two { n: 3, ..w };
    take(w2.a);
    let mut i = 0;
    while let Some(d) = (if i < 3 { Some(mk(200 + i)) } else { None }) {
        i += 1;
        if i == 2 {
            continue;
        }
        take(d);
    }
    let mut s;
    loop {
        s = mk(300);
        if s.0 == 300 {
            break;
        }
        drop(s);
    }
    log(s.0);
    unsafe { LOG }
}

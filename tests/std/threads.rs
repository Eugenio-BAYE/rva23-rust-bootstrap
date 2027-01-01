// Copyright (C) 2026 Eugenio BAYE

use std::{
    cell::RefCell,
    collections::HashMap,
    sync::{
        atomic::{AtomicU64, AtomicU8, Ordering::*},
        mpsc, Barrier, Condvar, Mutex, OnceLock, RwLock,
    },
    thread,
    time::Duration,
};
struct Loud(&'static str, u32);
impl Drop for Loud {
    fn drop(&mut self) {
        ENDS.fetch_add(self.1 as u64, SeqCst);
    }
}
static ENDS: AtomicU64 = AtomicU64::new(0);
static BYTES: [AtomicU8; 4] = [const { AtomicU8::new(0) }; 4];
static ONCE: OnceLock<String> = OnceLock::new();
thread_local! { static OWN: RefCell<Vec<Loud>> = RefCell::new(vec![]); static N: std::cell::Cell<u32> = const { std::cell::Cell::new(5) }; }
fn main() {
    let count = AtomicU64::new(0);
    let map = Mutex::new(HashMap::new());
    let rw = RwLock::new(0u64);
    thread::scope(|s| {
        let mut threads = Vec::new();
        for i in 0..8u64 {
            let (count, map, rw) = (&count, &map, &rw);
            let thread = s.spawn(move || {
                for j in 0..2000u64 {
                    count.fetch_add(j, Relaxed);
                    BYTES[(j % 4) as usize].fetch_add(1, SeqCst);
                    *map.lock().unwrap().entry(j % 10).or_insert(0u64) += i;
                    if j % 100 == 0 {
                        *rw.write().unwrap() += 1;
                    } else {
                        let _ = *rw.read().unwrap();
                    }
                }
                OWN.with(|o| o.borrow_mut().push(Loud("x", 1 + i as u32)));
                N.set(N.get() + 1);
                assert_eq!(N.get(), 6);
                let v: Vec<Box<u64>> = (0..500).map(Box::new).collect();
                assert_eq!(v.iter().map(|x| **x).sum::<u64>(), 124750);
                ONCE.get_or_init(|| "once".to_string());
            });
            threads.push(thread);
        }
        // scope does not wait for the drop of the values of OWN, but join does
        for thread in threads {
            thread.join().unwrap();
        }
    });
    let mut all: Vec<_> = map.into_inner().unwrap().into_iter().collect();
    all.sort();
    println!(
        "{} {:?} {} {}",
        count.load(SeqCst),
        all,
        rw.into_inner().unwrap(),
        ONCE.get().unwrap()
    );
    println!(
        "{:?} N {}",
        BYTES.iter().map(|b| b.load(SeqCst)).collect::<Vec<_>>(),
        N.get()
    );
    let (tx, rx) = mpsc::channel();
    let hs: Vec<_> = (0..4)
        .map(|i| {
            let tx = tx.clone();
            thread::Builder::new()
                .name(format!("worker {i}"))
                .spawn(move || {
                    for k in 0..50 {
                        tx.send(i * 100 + k).unwrap();
                    }
                    thread::current().name().unwrap().len()
                })
                .unwrap()
        })
        .collect();
    drop(tx);
    println!(
        "{} {}",
        rx.iter().sum::<i32>(),
        hs.into_iter().map(|h| h.join().unwrap()).sum::<usize>()
    );
    println!("ends {}", ENDS.load(SeqCst));
    let pair = (Mutex::new(false), Condvar::new());
    let b = Barrier::new(2);
    thread::scope(|s| {
        s.spawn(|| {
            b.wait();
            thread::sleep(Duration::from_millis(20));
            *pair.0.lock().unwrap() = true;
            pair.1.notify_one();
        });
        b.wait();
        let mut g = pair.0.lock().unwrap();
        while !*g {
            g = pair.1.wait(g).unwrap();
        }
        println!("woke {}", *g);
    });
    let r = pair
        .1
        .wait_timeout(pair.0.lock().unwrap(), Duration::from_millis(10))
        .unwrap();
    println!("{}", r.1.timed_out());
    for _ in 0..300 {
        drop(thread::spawn(|| 1));
    } // nobody waits
    let d: u32 = (0..300u32)
        .map(|i| thread::spawn(move || i).join().unwrap())
        .sum();
    println!("{d}");
    println!("{}", thread::available_parallelism().is_ok());
}

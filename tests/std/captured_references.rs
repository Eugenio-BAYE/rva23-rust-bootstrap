// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Eugenio BAYE

// A closure that uses a reference keeps the reference, not the address of the variable that
// has it: the closure can live longer than this variable

struct Counter {
    count: usize,
    text: String,
}

fn sum(counter: &Counter, number: usize) -> usize {
    counter.count + number
}

fn grow(counter: &mut Counter) {
    counter.count += 1;
    counter.text.push('x');
}

fn lengths(text: &str, numbers: &[usize]) -> usize {
    text.len() * 10 + numbers.len()
}

fn same<T>(value: T) -> T {
    value
}

impl Counter {
    fn sum(&self, number: usize) -> usize {
        self.count + number
    }

    fn with_field(&self) -> impl Fn(usize) -> usize + '_ {
        |number| self.count + number
    }

    fn with_method(&self) -> impl Fn(usize) -> usize + '_ {
        |number| self.sum(number)
    }

    fn with_argument(&self) -> impl Fn(usize) -> usize + '_ {
        |number| sum(self, number)
    }

    fn with_closure_inside(&self) -> impl Fn(usize) -> usize + '_ {
        |number| {
            let inside = |other: usize| sum(self, other) + lengths(&self.text, &[]);
            inside(number)
        }
    }

    fn with_change(&mut self) -> impl FnMut() -> usize + '_ {
        || {
            grow(self);
            self.count
        }
    }

    fn grow_four_times(&mut self) {
        let mut grow_twice = || {
            grow(self);
            grow(self)
        };
        grow_twice();
        grow_twice();
        self.count += 100;
    }
}

// References with a length
fn with_lengths<'a>(text: &'a str, numbers: &'a [usize]) -> impl Fn() -> usize + 'a {
    || lengths(text, numbers)
}

struct Pair<'a> {
    left: &'a Counter,
    right: &'a mut Counter,
}

impl Pair<'_> {
    fn with_fields(&mut self) -> impl FnMut(usize) -> usize + '_ {
        |number| {
            grow(self.right);
            sum(self.left, number) + self.right.count
        }
    }
}

// Write over the memory of the functions that ended
fn use_stack(number: usize) {
    std::hint::black_box([number; 100]);
}

fn only_read(counter: &Counter) {
    let field = counter.with_field();
    let method = counter.with_method();
    let argument = counter.with_argument();
    let inside = counter.with_closure_inside();
    use_stack(77);
    println!("{} {} {} {}", field(1), method(1), argument(1), inside(1));

    let given = || same(counter).count + sum(counter, 1);
    println!("{}", given());
}

fn change(counter: &mut Counter) {
    let mut change = counter.with_change();
    use_stack(78);
    println!("{} {}", change(), change());
}

fn change_right(mut pair: Pair) {
    let mut fields = pair.with_fields();
    use_stack(80);
    println!("{} {}", fields(1), fields(2));
}

fn boxed<R>(make: impl FnOnce() -> R) -> Box<(R, u8)> {
    Box::new((make(), 1))
}

// The * and the .0 are for the result of the call, not for what the closure takes
fn inside_a_temporary(counter: &Counter) {
    let length = (*boxed(|| {
        let Counter { count, ref text } = *counter;
        count as usize + text.len()
    }))
    .0;
    println!("{length}");
}

fn main() {
    let mut counter = Counter {
        count: 5,
        text: String::from("ab"),
    };
    only_read(&counter);
    inside_a_temporary(&counter);
    change(&mut counter);
    counter.grow_four_times();
    println!("{} {}", counter.count, counter.text);

    let both = with_lengths("abc", &[1, 2]);
    use_stack(79);
    println!("{}", both());

    let other = Counter {
        count: 50,
        text: String::new(),
    };
    change_right(Pair {
        left: &other,
        right: &mut counter,
    });
    println!("{}", counter.text);
}

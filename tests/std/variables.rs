// The variables of the process, such as PATH
use std::env;

fn main() {
    let count = env::vars().count();
    println!("{:?}", env::var("RVA23_TEST"));
    // SAFETY: there is only one thread
    unsafe {
        env::set_var("RVA23_TEST", "first");
        env::set_var("RVA23_TEST_MORE", "a=b");
    }
    println!(
        "{:?} {:?}",
        env::var("RVA23_TEST"),
        env::var("RVA23_TEST_MORE")
    );
    unsafe { env::set_var("RVA23_TEST", "the second value") };
    println!(
        "{:?} {}",
        env::var("RVA23_TEST"),
        env::vars().count() - count
    );
    unsafe {
        env::remove_var("RVA23_TEST");
        env::remove_var("RVA23_TEST_NEVER");
    }
    println!(
        "{:?} {:?}",
        env::var("RVA23_TEST"),
        env::var("RVA23_TEST_MORE")
    );
    println!("{}", env::vars().count() - count);
}

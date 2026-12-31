// Copyright (C) 2026 Eugenio BAYE

// A macro program: its process, and the messages between it and rust2. runtime/macros.rs is the
// other side and explains the messages

const LINUX_DUP3: u64 = 24;
const LINUX_SOCKETPAIR: u64 = 199;
const LINUX_EXECVE: u64 = 221;
// A link between two processes on the same computer, for bytes
const SOCKET_LOCAL: u64 = 1;
// Bytes in order, and the next programs do not have it
const SOCKET_BYTES: u64 = 1 | 0x80000;
// clone tells the parent when the child ends, like fork
const SIGNAL_CHILD: u64 = 17;
// The program uses its file 0 for the link
const LINK_OF_PROGRAM: u64 = 0;
const FAILED_START: u64 = 127;

// Place that is always free at the end of a message, for the numbers
const FREE_SIZE: usize = 64;

// The two ends of the link
struct Link {
    here: i32,
    there: i32,
}

// The variables of rust2 when it started, for the programs
static mut ENVIRONMENT: *mut *mut u8 = 0 as *mut *mut u8;
// The message that is written, and the one that is read
static mut MESSAGE: *mut u8 = 0 as *mut u8;
static mut MESSAGE_SIZE: usize = 0;
static mut ANSWER: *mut u8 = 0 as *mut u8;
static mut ANSWER_SIZE: usize = 0;
static mut ANSWER_AT: usize = 0;

unsafe fn linux(number: u64, first: u64, second: u64, third: u64, fourth: u64) -> i64 {
    return syscall(number, first, second, third, fourth, 0, 0);
}

// The result is the file number of the link
unsafe fn start_program(path: *mut u8) -> u64 {
    let mut link = Link { here: 0, there: 0 };
    let ends = &mut link as *mut Link as u64;
    if linux(LINUX_SOCKETPAIR, SOCKET_LOCAL, SOCKET_BYTES, 0, ends) < 0 {
        stop_with_message(b"cannot make a link for a macro program");
    }
    let child = linux(LINUX_CLONE, SIGNAL_CHILD, 0, 0, 0);
    if child < 0 {
        stop_with_message(b"cannot start a process for a macro program");
    }
    if child == 0 {
        become_program(path, link.there as u64);
    }
    close_file(link.there as i64);
    return link.here as u64;
}

// In the new process: this only returns to stop
unsafe fn become_program(path: *mut u8, link: u64) {
    linux(LINUX_DUP3, link, LINK_OF_PROGRAM, 0, 0);
    let mut arguments: [*mut u8; 2] = [path, 0 as *mut u8];
    let list = &mut arguments as *mut [*mut u8; 2] as u64;
    linux(LINUX_EXECVE, path as u64, list, ENVIRONMENT as u64, 0);
    write(2, text_of_path(path));
    write(2, b": cannot start this macro program\n");
    exit(FAILED_START);
}

unsafe fn send_number(number: u32) {
    *(MESSAGE.add(MESSAGE_SIZE) as *mut [u8; 4]) = [
        number as u8,
        (number >> 8) as u8,
        (number >> 16) as u8,
        (number >> 24) as u8,
    ];
    MESSAGE_SIZE += 4;
}

unsafe fn send_text(text: &[u8]) {
    send_number(text.len() as u32);
    let is_full = MESSAGE_SIZE + text.len() + FREE_SIZE > SMALL_TABLE_SIZE as usize;
    if is_full {
        stop_with_message(b"too many tokens for a macro program");
    }
    copy_memory(
        MESSAGE.add(MESSAGE_SIZE),
        text.as_ptr() as *mut u8,
        text.len(),
    );
    MESSAGE_SIZE += text.len();
}

// The size is the first number of a message
unsafe fn start_message() {
    MESSAGE_SIZE = 0;
    send_number(0);
}

unsafe fn write_number_at(place: usize, number: u32) {
    let end = MESSAGE_SIZE;
    MESSAGE_SIZE = place;
    send_number(number);
    MESSAGE_SIZE = end;
}

// Write the size at the start, and send the message to the program
unsafe fn finish_message(link: u64) {
    write_number_at(0, MESSAGE_SIZE as u32 - 4);
    let mut done: usize = 0;
    while done < MESSAGE_SIZE {
        let mut size = MESSAGE_SIZE - done;
        if size > LONGEST_TEXT {
            size = LONGEST_TEXT;
        }
        write(link, bytes(MESSAGE.add(done), size));
        done += size;
    }
}

// False if the program has stopped
unsafe fn read_bytes(link: u64, size: usize) -> bool {
    if size > SMALL_TABLE_SIZE as usize {
        stop_with_message(b"wrong message from a macro program");
    }
    let mut done: usize = 0;
    while done < size {
        let to = ANSWER.add(done) as u64;
        let count = linux(LINUX_READ, link, to, (size - done) as u64, 0);
        if count <= 0 {
            return false;
        }
        done += count as usize;
    }
    ANSWER_SIZE = size;
    ANSWER_AT = 0;
    return true;
}

unsafe fn read_message(link: u64) -> bool {
    if !read_bytes(link, 4) {
        return false;
    }
    return read_bytes(link, answer_number() as usize);
}

// The next number of the message that was read
unsafe fn answer_number() -> u32 {
    if ANSWER_AT + 4 > ANSWER_SIZE {
        stop_with_message(b"message of a macro program too short");
    }
    let at = ANSWER.add(ANSWER_AT);
    ANSWER_AT += 4;
    return (*at as u32)
        | ((*at.add(1) as u32) << 8)
        | ((*at.add(2) as u32) << 16)
        | ((*at.add(3) as u32) << 24);
}

unsafe fn answer_text<'a>() -> &'a [u8] {
    let size = answer_number() as usize;
    if ANSWER_AT + size > ANSWER_SIZE {
        stop_with_message(b"message of a macro program too short");
    }
    let text = bytes(ANSWER.add(ANSWER_AT), size);
    ANSWER_AT += size;
    return text;
}

// A name keeps its text, and the next message is written over this one
unsafe fn answer_name() -> u32 {
    let start = TEXTS_SIZE;
    add_all_text(answer_text());
    return name_number(text_since(start));
}

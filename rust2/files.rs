// Copyright (C) 2026 Eugenio BAYE

// The source files, the line and the column of a place, and the errors that show them

// The sources. File 0 has the text that rust2 writes itself, for macros like
// concat!
struct File {
    path: *mut u8,
    text: *mut u8,
    size: usize,
    edition: u32,
}

const FILES_MAX: usize = 65536;
static mut FILES: *mut File = 0 as *mut File;
static mut FILES_COUNT: usize = 0;
// By file: where its lines start, 0 if it is not known
static mut FILE_LINES: *mut *mut u32 = 0 as *mut *mut u32;
static mut FILE_LINES_COUNT: *mut u32 = 0 as *mut u32;
static mut LINE_STARTS: *mut u32 = 0 as *mut u32;
static mut LINE_STARTS_COUNT: usize = 0;

unsafe fn file_with_number<'a>(number: u16) -> &'a mut File {
    return &mut *FILES.add(number as usize);
}

unsafe fn file_text<'a>(file: u16) -> &'a [u8] {
    let file_info = file_with_number(file);
    return bytes(file_info.text, file_info.size);
}

// Line of a place in a text, from 1
unsafe fn line_in_text(text: &[u8], place: usize) -> u64 {
    let mut line: u64 = 1;
    let mut i: usize = 0;
    while i < place && i < text.len() {
        if text[i] == b'\n' {
            line += 1;
        }
        i += 1;
    }
    return line;
}

// The place in the source of a call whose code has an error
unsafe fn put_call(call: u32) {
    let token_info = first_call(call);
    put(b"in the code of the macro at ");
    put(text_of_path(file_with_number(token_info.file).path));
    put(b":");
    let line = line_in_text(file_text(token_info.file), token_info.start as usize);
    put_number(line);
    put(b"\n");
}

// Stop, and show the line of this token
unsafe fn fail_at_token(token_id: usize, message: &[u8]) {
    let token_info = token(token_id);
    fail_at(token_info.file, token_info.start as usize, message);
}

const SHOWN_MAX: usize = 100;

// The text from a place to the end of its line, without the end of a long line
unsafe fn rest_of_line(text: &[u8], place: usize) -> &[u8] {
    if place >= text.len() {
        return b"";
    }
    let mut end = place;
    while end < text.len() && end - place < SHOWN_MAX && text[end] != b'\n' {
        end += 1;
    }
    return &text[place..end];
}

// Write an error with its place, and stop
unsafe fn fail_at(file: u16, place: usize, message: &[u8]) {
    let text = file_text(file);
    flush();
    if file == 0 {
        // A macro made this text
        let call = call_of_made_text(place);
        if call != 0 {
            put_call(call);
        }
    }
    let path = file_with_number(file).path;
    put(text_of_path(path));
    put(b":");
    put_number(line_in_text(text, place));
    put(b": ");
    put(message);
    put(b"\n");
    put(rest_of_line(text, place));
    put(b"\n");
    write(2, &OUTPUT[..OUTPUT_SIZE]);
    exit(1);
}

// Line of a place in a file, from 1
unsafe fn line_of(file: u16, place: u32) -> u32 {
    let lines = FILE_LINES.add(file as usize);
    let count = FILE_LINES_COUNT.add(file as usize);
    if *count == 0 {
        *lines = LINE_STARTS.add(LINE_STARTS_COUNT);
        *count = find_line_starts(file_text(file), *lines) as u32;
        LINE_STARTS_COUNT += *count as usize;
    }
    return line_with_place(*lines, *count as usize, place) as u32 + 1;
}

// Write the start of each line of a text. The result is the count of lines
unsafe fn find_line_starts(text: &[u8], starts: *mut u32) -> usize {
    *starts = 0;
    let mut count: usize = 1;
    let mut i: usize = 0;
    while i < text.len() {
        if text[i] == b'\n' {
            *starts.add(count) = i as u32 + 1;
            count += 1;
        }
        i += 1;
    }
    return count;
}

// The last line that starts at this place or before, from 0. Each step removes half of the lines
unsafe fn line_with_place(starts: *mut u32, count: usize, place: u32) -> usize {
    let mut first: usize = 0;
    let mut end = count;
    while end - first > 1 {
        let middle = (first + end) / 2;
        if *starts.add(middle) <= place {
            first = middle;
        } else {
            end = middle;
        }
    }
    return first;
}

// Column of a place in its line, in characters from 1
unsafe fn column_of(file: u16, place: u32, line: u32) -> u64 {
    let lines = *FILE_LINES.add(file as usize);
    let line_start = *lines.add(line as usize - 1);
    return column_in_line(file_text(file), line_start, place);
}

// The other bytes of a character are 10xxxxxx
fn is_first_byte_of_character(byte: u8) -> bool {
    return byte & 0xC0 != 0x80;
}

unsafe fn column_in_line(text: &[u8], line_start: u32, place: u32) -> u64 {
    let mut column: u64 = 1;
    let mut i = line_start as usize;
    while i < place as usize {
        if is_first_byte_of_character(text[i]) {
            column += 1;
        }
        i += 1;
    }
    return column;
}

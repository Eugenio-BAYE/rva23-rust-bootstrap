// Copyright (C) 2026 Eugenio BAYE

// Cut a source file in tokens. Spaces and comments are removed, except the comments that a
// macro can see. A symbol is
// always one character: for "<<=", the parser looks if the tokens touch.

#[derive(Clone, Copy, PartialEq)]
enum TokenKind {
    Name,
    // r#name
    RawName,
    // 'name
    Lifetime,
    Integer,
    Float,
    // 'c' and b'c'
    Character,
    Byte,
    // "text", b"text" and c"text", also with r
    Text,
    ByteText,
    CText,
    Symbol,
    // ( [ { and ) ] }
    Open,
    Close,
    // A comment like /// or //!. Only macros can see it, as #[doc = "text"]
    Doc,
    End,
}

#[derive(Clone, Copy)]
struct Token {
    kind: TokenKind,
    // The character of a symbol or of a bracket, 0 for the others. Brackets with 0
    // are not in the source: a macro puts them around a part like $a:expr. Then
    // start is the kind of the part, like K_EXPR, and end is 1 if the parser must
    // see them, for a value or a type of more than one token
    symbol: u8,
    file: u16,
    // Macro that wrote this token, 0 if it is in the source. See expand.rs
    context: u32,
    // Place in the file
    start: u32,
    end: u32,
    // Number of a name or of a lifetime without ', or for Open and Close, the place
    // of the other one in the tokens
    value: u32,
}

static mut TOKENS: *mut Token = 0 as *mut Token;
static mut TOKENS_COUNT: usize = 0;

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

unsafe fn file_with_number<'a>(number: u16) -> &'a mut File {
    return &mut *FILES.add(number as usize);
}

unsafe fn file_text<'a>(file: u16) -> &'a [u8] {
    let file_info = file_with_number(file);
    return bytes(file_info.text, file_info.size);
}

unsafe fn token<'a>(token_id: usize) -> &'a mut Token {
    return &mut *TOKENS.add(token_id);
}

unsafe fn token_text<'a>(token_info: &Token) -> &'a [u8] {
    return &file_text(token_info.file)[token_info.start as usize..token_info.end as usize];
}

unsafe fn add_token(token_info: Token) {
    if TOKENS_COUNT as u64 > TABLE_SIZE / 32 {
        stop_with_message(b"too many tokens");
    }
    *TOKENS.add(TOKENS_COUNT) = token_info;
    TOKENS_COUNT += 1;
}

// Read a file, and add its tokens. The result is the first one
unsafe fn read_tokens(path: *mut u8, edition: u32) -> usize {
    let text = read_file(path);
    if FILES_COUNT == FILES_MAX {
        stop_with_message(b"too many files");
    }
    *file_with_number(FILES_COUNT as u16) = File {
        path,
        text: text.as_ptr() as *mut u8,
        size: text.len(),
        edition,
    };
    FILES_COUNT += 1;
    let first = TOKENS_COUNT;
    let mut lexer = Lexer {
        file: (FILES_COUNT - 1) as u16,
        text,
        at: 0,
        open: 0,
    };
    lexer.skip_first_line();
    lexer.all();
    return first;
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

// Write an error with its place, and stop
unsafe fn fail_at(file: u16, place: usize, message: &[u8]) {
    let text = file_text(file);
    flush();
    let call = if file == 0 {
        call_of_made_text(place)
    } else {
        0
    };
    if call != 0 {
        put_call(call);
    }
    let path = file_with_number(file).path;
    put(text_of_path(path));
    put(b":");
    put_number(line_in_text(text, place));
    put(b": ");
    put(message);
    put(b"\n");
    // The text there, without the end of a long line
    let mut end = if place < text.len() {
        place
    } else {
        text.len()
    };
    let start = end;
    while end < text.len() && end - start < 100 && text[end] != b'\n' {
        end += 1;
    }
    put(&text[start..end]);
    put(b"\n");
    write(2, &OUTPUT[..OUTPUT_SIZE]);
    exit(1);
}

// By file: where its lines start, 0 if it is not known
static mut FILE_LINES: *mut *mut u32 = 0 as *mut *mut u32;
static mut FILE_LINES_COUNT: *mut u32 = 0 as *mut u32;
static mut LINE_STARTS: *mut u32 = 0 as *mut u32;
static mut LINE_STARTS_COUNT: usize = 0;

// Line of a place in a file, from 1
unsafe fn line_of(file: u16, place: u32) -> u32 {
    let lines = FILE_LINES.add(file as usize);
    let count = FILE_LINES_COUNT.add(file as usize);
    if *count == 0 {
        let text = file_text(file);
        *lines = LINE_STARTS.add(LINE_STARTS_COUNT);
        *(*lines) = 0;
        *count = 1;
        let mut i: usize = 0;
        while i < text.len() {
            if text[i] == b'\n' {
                *(*lines).add(*count as usize) = i as u32 + 1;
                *count += 1;
            }
            i += 1;
        }
        LINE_STARTS_COUNT += *count as usize;
    }
    // The last line that starts before the place
    let mut first: u32 = 0;
    let mut end = *count;
    while end - first > 1 {
        let middle = (first + end) / 2;
        if *(*lines).add(middle as usize) <= place {
            first = middle;
        } else {
            end = middle;
        }
    }
    return first + 1;
}

// Column of a place in its line, in characters from 1
unsafe fn column_of(file: u16, place: u32, line: u32) -> u64 {
    let text = file_text(file);
    let mut i = *(*FILE_LINES.add(file as usize)).add(line as usize - 1) as usize;
    let mut column: u64 = 1;
    while i < place as usize {
        if text[i] & 0xc0 != 0x80 {
            column += 1;
        }
        i += 1;
    }
    return column;
}

struct Lexer<'a> {
    file: u16,
    text: &'a [u8],
    at: usize,
    // Last Open token without its Close, + 1. 0 if there is none
    open: usize,
}

fn is_digit(character: u8) -> bool {
    return character >= b'0' && character <= b'9';
}

// Letters outside ASCII are accepted without a check
fn starts_name(character: u8) -> bool {
    return match character {
        b'a'..=b'z' | b'A'..=b'Z' | b'_' | 128..=255 => true,
        _ => false,
    };
}

fn is_in_name(character: u8) -> bool {
    return starts_name(character) || is_digit(character);
}

impl<'a> Lexer<'a> {
    // A character further in the file, 0 after the end
    fn peek(&self, distance: usize) -> u8 {
        if self.at + distance < self.text.len() {
            self.text[self.at + distance]
        } else {
            0
        }
    }

    unsafe fn fail(&self, message: &[u8]) {
        fail_at(self.file, self.at, message);
    }

    // Size of the space at this place, 0 if there is none
    fn space_size(&self) -> usize {
        match self.peek(0) {
            b' ' | 9..=13 => 1,
            // U+0085
            0xC2 => {
                if self.peek(1) == 0x85 {
                    2
                } else {
                    0
                }
            }
            // U+200E, U+200F, U+2028 and U+2029
            0xE2 => {
                let character = self.peek(2);
                let is_unicode_space = self.peek(1) == 0x80
                    && (character == 0x8E
                        || character == 0x8F
                        || character == 0xA8
                        || character == 0xA9);
                if is_unicode_space {
                    3
                } else {
                    0
                }
            }
            _ => 0,
        }
    }

    // Comments with /* can be inside each other
    unsafe fn skip_comment(&mut self) {
        let mut depth: u64 = 0;
        loop {
            if self.at >= self.text.len() {
                self.fail(b"comment without end");
            }
            let opens_comment = self.peek(0) == b'/' && self.peek(1) == b'*';
            let closes_comment = self.peek(0) == b'*' && self.peek(1) == b'/';
            if opens_comment {
                depth += 1;
                self.at += 2;
            } else if closes_comment {
                depth -= 1;
                self.at += 2;
                if depth == 0 {
                    return;
                }
            } else {
                self.at += 1;
            }
        }
    }

    // ///, //!, /** or /*!, but not ////, /*** or /**/
    fn is_doc_comment(&self) -> bool {
        let second = self.peek(1);
        let third = self.peek(2);
        let is_comment = self.peek(0) == b'/' && (second == b'/' || second == b'*');
        if !is_comment {
            return false;
        }
        let is_empty = second == b'*' && self.peek(3) == b'/';
        return third == b'!' || third == second && self.peek(3) != second && !is_empty;
    }

    unsafe fn read_doc_comment(&mut self) -> TokenKind {
        if self.peek(1) == b'*' {
            self.skip_comment();
            return TokenKind::Doc;
        }
        while self.at < self.text.len() && self.peek(0) != b'\n' {
            self.at += 1;
        }
        return TokenKind::Doc;
    }

    unsafe fn skip_spaces(&mut self) {
        loop {
            let space = self.space_size();
            let starts_line_comment = self.peek(0) == b'/' && self.peek(1) == b'/';
            let starts_comment = self.peek(0) == b'/' && self.peek(1) == b'*';
            if space > 0 {
                self.at += space;
            } else if self.is_doc_comment() {
                return;
            } else if starts_line_comment {
                while self.at < self.text.len() && self.peek(0) != b'\n' {
                    self.at += 1;
                }
            } else if starts_comment {
                self.skip_comment();
            } else {
                return;
            }
        }
    }

    // The first line can be #!, for a script
    unsafe fn skip_first_line(&mut self) {
        let has_byte_order_mark =
            self.peek(0) == 0xEF && self.peek(1) == 0xBB && self.peek(2) == 0xBF;
        if has_byte_order_mark {
            self.at = 3;
        }
        let has_no_script_line = self.peek(0) != b'#' || self.peek(1) != b'!';
        if has_no_script_line {
            return;
        }
        let start = self.at;
        self.at += 2;
        self.skip_spaces();
        if self.peek(0) == b'[' {
            self.at = start;
            return;
        }
        self.at = start;
        while self.at < self.text.len() && self.peek(0) != b'\n' {
            self.at += 1;
        }
    }

    // Nothing is skipped if there is no name
    fn skip_name(&mut self) {
        while is_in_name(self.peek(0)) && self.space_size() == 0 {
            self.at += 1;
        }
    }

    // After the first " or '
    unsafe fn skip_text(&mut self, end: u8) {
        while self.peek(0) != end {
            if self.at >= self.text.len() {
                self.fail(b"text without end");
            }
            if self.peek(0) == b'\\' {
                self.at += 1;
            }
            self.at += 1;
        }
        self.at += 1;
    }

    // At the first # or " of a raw text
    unsafe fn skip_raw_text(&mut self) {
        let mut count: usize = 0;
        while self.peek(0) == b'#' {
            count += 1;
            self.at += 1;
        }
        self.at += 1;
        loop {
            if self.at >= self.text.len() {
                self.fail(b"text without end");
            }
            let character = self.peek(0);
            self.at += 1;
            if character == b'"' {
                let mut index: usize = 0;
                while index < count && self.peek(index) == b'#' {
                    index += 1;
                }
                if index == count {
                    self.at += count;
                    return;
                }
            }
        }
    }

    // True for " and for # that are followed by "
    fn is_raw_text(&self, from: usize) -> bool {
        let mut place = from;
        while self.peek(place) == b'#' {
            place += 1;
        }
        return self.peek(place) == b'"';
    }

    fn skip_digits(&mut self) {
        while is_digit(self.peek(0)) || self.peek(0) == b'_' {
            self.at += 1;
        }
    }

    // True if e is followed by a number
    fn is_exponent(&self) -> bool {
        let has_no_exponent = self.peek(0) != b'e' && self.peek(0) != b'E';
        if has_no_exponent {
            return false;
        }
        let mut place: usize = 1;
        let has_sign = self.peek(1) == b'+' || self.peek(1) == b'-';
        if has_sign {
            place = 2;
        }
        while self.peek(place) == b'_' {
            place += 1;
        }
        return is_digit(self.peek(place));
    }

    fn read_number(&mut self) -> TokenKind {
        let mut kind = TokenKind::Integer;
        let base = self.peek(1);
        let has_base = self.peek(0) == b'0' && (base == b'x' || base == b'o' || base == b'b');
        if has_base {
            // The digits and the type after them
            self.skip_name();
            return kind;
        }
        self.skip_digits();
        // 1..2 and 1.max(2) start with an integer
        let has_fraction =
            self.peek(0) == b'.' && self.peek(1) != b'.' && !starts_name(self.peek(1));
        if has_fraction {
            kind = TokenKind::Float;
            self.at += 1;
            if is_digit(self.peek(0)) {
                self.skip_digits();
            }
        }
        if self.is_exponent() {
            kind = TokenKind::Float;
            self.at += 2;
            self.skip_digits();
        }
        self.skip_name();
        return kind;
    }

    // Size of the character at this place, in UTF-8
    fn character_size(&self, place: usize) -> usize {
        match self.peek(place) {
            0xC0..=0xDF => 2,
            0xE0..=0xEF => 3,
            0xF0..=0xFF => 4,
            _ => 1,
        }
    }

    // 'c' or 'name
    unsafe fn read_quote(&mut self) -> TokenKind {
        let is_character = self.peek(1) == b'\\' || self.peek(1 + self.character_size(1)) == b'\'';
        self.at += 1;
        if is_character {
            self.skip_text(b'\'');
            return TokenKind::Character;
        }
        let is_raw = self.peek(0) == b'r' && self.peek(1) == b'#';
        if is_raw {
            self.at += 2;
        }
        if !starts_name(self.peek(0)) {
            self.fail(b"name expected after '");
        }
        self.skip_name();
        return TokenKind::Lifetime;
    }

    // A name, or a text with letters before it
    unsafe fn read_word(&mut self) -> TokenKind {
        let first = self.peek(0);
        let second = self.peek(1);
        let is_raw_text = first == b'r' && self.is_raw_text(1);
        if is_raw_text {
            self.at += 1;
            self.skip_raw_text();
            return TokenKind::Text;
        }
        let is_raw_name = first == b'r' && second == b'#' && starts_name(self.peek(2));
        if is_raw_name {
            self.at += 2;
            self.skip_name();
            return TokenKind::RawName;
        }
        let is_byte = first == b'b' && second == b'\'';
        if is_byte {
            self.at += 2;
            self.skip_text(b'\'');
            return TokenKind::Byte;
        }
        let can_be_text = first == b'b' || first == b'c';
        if can_be_text {
            let kind = if first == b'b' {
                TokenKind::ByteText
            } else {
                TokenKind::CText
            };
            if second == b'"' {
                self.at += 2;
                self.skip_text(b'"');
                return kind;
            }
            let is_raw_bytes = second == b'r' && self.is_raw_text(2);
            if is_raw_bytes {
                self.at += 2;
                self.skip_raw_text();
                return kind;
            }
        }
        self.skip_name();
        return TokenKind::Name;
    }

    // Link the brackets two by two. Until its Close, value of an Open is the one
    // before it, + 1
    unsafe fn read_bracket(&mut self, character: u8) -> TokenKind {
        self.at += 1;
        let is_open_bracket = character == b'(' || character == b'[' || character == b'{';
        if is_open_bracket {
            return TokenKind::Open;
        }
        // In a text of rust2, the brackets are linked later
        let is_outside_file = self.file == 0 && FILES_COUNT > 1;
        if is_outside_file {
            return TokenKind::Close;
        }
        if self.open == 0 {
            self.fail(b"bracket without start");
        }
        let first = token(self.open - 1).symbol;
        let right = match first {
            b'(' => b')',
            b'[' => b']',
            _ => b'}',
        };
        if character != right {
            self.fail(b"wrong bracket");
        }
        return TokenKind::Close;
    }

    unsafe fn read_token(&mut self) -> TokenKind {
        let character = self.peek(0);
        if is_digit(character) {
            return self.read_number();
        }
        if starts_name(character) {
            return self.read_word();
        }
        if self.is_doc_comment() {
            return self.read_doc_comment();
        }
        match character {
            b'\'' => self.read_quote(),
            b'"' => {
                self.at += 1;
                self.skip_text(b'"');
                TokenKind::Text
            }
            b'(' | b'[' | b'{' | b')' | b']' | b'}' => self.read_bracket(character),
            b';' | b',' | b'.' | b'@' | b'#' | b'~' | b'?' | b':' | b'$' | b'=' | b'!' | b'<'
            | b'>' | b'-' | b'&' | b'|' | b'+' | b'*' | b'/' | b'^' | b'%' => {
                self.at += 1;
                TokenKind::Symbol
            }
            _ => {
                self.fail(b"unknown character");
                TokenKind::End
            }
        }
    }

    unsafe fn value_of_token(&mut self, kind: TokenKind, start: usize) -> u32 {
        match kind {
            TokenKind::Name => name_number(&self.text[start..self.at]),
            TokenKind::RawName => name_number(&self.text[start + 2..self.at]),
            TokenKind::Lifetime => {
                let raw = self.text[start + 1] == b'r'
                    && self.at > start + 2
                    && self.text[start + 2] == b'#';
                name_number(&self.text[start + (if raw { 3 } else { 1 })..self.at])
            }
            TokenKind::Open => {
                let before = self.open;
                self.open = TOKENS_COUNT + 1;
                before as u32
            }
            TokenKind::Close => {
                if self.open == 0 {
                    return 0;
                }
                let other = self.open - 1;
                self.open = token(other).value as usize;
                token(other).value = TOKENS_COUNT as u32;
                other as u32
            }
            _ => 0,
        }
    }

    unsafe fn all(&mut self) {
        self.all_open();
        if self.open != 0 {
            self.fail(b"bracket without end");
        }
        add_token(Token {
            kind: TokenKind::End,
            symbol: 0,
            file: self.file,
            context: 0,
            start: self.at as u32,
            end: self.at as u32,
            value: 0,
        });
    }

    // Add all the tokens of the text to TOKENS. Brackets can be not closed
    unsafe fn all_open(&mut self) {
        loop {
            self.skip_spaces();
            let start = self.at;
            if start >= self.text.len() {
                return;
            }
            let kind = self.read_token();
            match kind {
                // A type can follow, like after a number
                TokenKind::Character
                | TokenKind::Byte
                | TokenKind::Text
                | TokenKind::ByteText
                | TokenKind::CText => self.skip_name(),
                _ => {}
            }
            if self.at > self.text.len() {
                self.fail(b"text without end");
            }
            let value = self.value_of_token(kind, start);
            let symbol = match kind {
                TokenKind::Symbol | TokenKind::Open | TokenKind::Close => self.text[start],
                _ => 0,
            };
            add_token(Token {
                kind,
                symbol,
                file: self.file,
                context: 0,
                start: start as u32,
                end: self.at as u32,
                value,
            });
        }
    }
}

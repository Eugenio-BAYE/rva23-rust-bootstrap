// Copyright (C) 2026 Eugenio BAYE

// format_args!: make a core::fmt::Arguments. Its template and its flags are explained in
// core/src/fmt/mod.rs

const PLUS_BIT: u32 = 0x200000;
const MINUS_BIT: u32 = 0x400000;
const OTHER_BIT: u32 = 0x800000;
const ZERO_BIT: u32 = 0x1000000;
const LOWER_HEX_BIT: u32 = 0x2000000;
const UPPER_HEX_BIT: u32 = 0x4000000;
const WIDTH_BIT: u32 = 0x8000000;
const EVERY_PIECE: u32 = 0xC0;
const HAS_INDEX: u32 = 8;
// A longer piece has its size in 2 bytes after this byte
const LONG_PIECE: usize = 128;
const LONGEST_PIECE: usize = 65535;
const ALIGN_RIGHT: u32 = 0x20000000;
const ALIGN_CENTER: u32 = 0x40000000;
const PRECISION_BIT: u32 = 0x10000000;
const NO_ALIGN: u32 = 0x60000000;
const NO_COUNT: u32 = 0xffffffff;
// Not a byte of the text, where even \0 is possible
const PLACEHOLDER: u32 = 0x100;

// The text, and what is between the last { and }
struct Format<'a> {
    text: &'a [u8],
    at: usize,
    // FormatArguments
    tree: u32,
    // Next value for {}
    next: u32,
    value: u32,
    flags: u32,
    fill: u32,
    // Numbers, or values if is_..._value. NO_COUNT if there is none
    width: u32,
    precision: u32,
    is_width_value: bool,
    is_precision_value: bool,
    // Function that makes the Argument
    function: &'a [u8],
}

// The core::fmt::Arguments
struct Template {
    text: *mut u8,
    length: usize,
    // Start of the text whose size is not written yet
    piece: usize,
    // Places in the frame of the addresses of the values, and of the list of Argument
    addresses: u32,
    list: u32,
    count: u32,
    kind: u32,
    size: u32,
}

unsafe fn new_format<'a>(tree_id: u32) -> Format<'a> {
    let mut literal = tree(tree_id).first;
    while tree(literal).kind == Node::Paren {
        literal = tree(literal).first;
    }
    let text = text_in_token(tree(literal).value as usize);
    return Format {
        text,
        at: 0,
        tree: tree_id,
        next: 0,
        value: 0,
        flags: 0,
        fill: 0,
        width: 0,
        precision: 0,
        is_width_value: false,
        is_precision_value: false,
        function: b"",
    };
}

unsafe fn format_value(format_call: u32) -> u32 {
    return if tree(format_call).kind == Node::StructField {
        tree(format_call).first
    } else {
        format_call
    };
}

fn align_flag(character: u8) -> u32 {
    return match character {
        b'<' => 0,
        b'>' => ALIGN_RIGHT,
        b'^' => ALIGN_CENTER,
        _ => NO_ALIGN,
    };
}

impl Format<'_> {
    // The character here, 0 after the end
    fn now(&self) -> u8 {
        return if self.at < self.text.len() {
            self.text[self.at]
        } else {
            0
        };
    }

    fn accept(&mut self, character: u8) -> bool {
        if self.now() != character {
            return false;
        }
        self.at += 1;
        return true;
    }

    fn is_end(&self) -> bool {
        return self.at >= self.text.len();
    }

    // The next byte, PLACEHOLDER after a { that starts one
    fn character(&mut self) -> u32 {
        let found_character = self.now();
        self.at += 1;
        let starts_placeholder = found_character == b'{' && !self.accept(b'{');
        if starts_placeholder {
            return PLACEHOLDER;
        }
        if found_character == b'}' {
            self.at += 1;
        }
        return found_character as u32;
    }

    fn number(&mut self) -> u32 {
        let mut value: u32 = 0;
        while is_digit(self.now()) {
            value = value * 10 + (self.now() - b'0') as u32;
            self.at += 1;
        }
        return value;
    }

    unsafe fn named_value(&self, name: u32) -> u32 {
        let mut index: u32 = 0;
        let mut current = tree(tree(self.tree).first).next;
        while current != 0 {
            let is_found = tree(current).kind == Node::StructField && tree(current).value == name;
            if is_found {
                return index;
            }
            index += 1;
            current = tree(current).next;
        }
        tree_fail(self.tree, b"unknown name in the text");
        return 0;
    }

    // Name or number of a value, NO_COUNT if there is none
    unsafe fn read_value(&mut self) -> u32 {
        if is_digit(self.now()) {
            return self.number();
        }
        let start = self.at;
        while is_in_name(self.now()) {
            self.at += 1;
        }
        if self.at == start {
            return NO_COUNT;
        }
        return self.named_value(name_number(&self.text[start..self.at]));
    }

    fn next_value(&mut self) -> u32 {
        self.next += 1;
        return self.next - 1;
    }

    // 5 or name$, for a width or a precision
    fn is_named_count(&self) -> bool {
        let mut i = self.at;
        while i < self.text.len() && is_in_name(self.text[i]) {
            i += 1;
        }
        return i > self.at && i < self.text.len() && self.text[i] == b'$';
    }

    unsafe fn read_count(&mut self) -> u32 {
        if self.is_named_count() {
            let number = self.read_value();
            self.at += 1;
            return number;
        }
        return if is_digit(self.now()) {
            self.number()
        } else {
            NO_COUNT
        };
    }

    // After {
    unsafe fn placeholder(&mut self) {
        self.value = self.read_value();
        self.flags = NO_ALIGN;
        self.fill = b' ' as u32;
        self.width = NO_COUNT;
        self.precision = NO_COUNT;
        self.is_width_value = false;
        self.is_precision_value = false;
        self.function = b"new_display";
        if self.accept(b':') {
            self.options();
        }
        while self.accept(b' ') {}
        if !self.accept(b'}') {
            tree_fail(self.tree, b"wrong text");
        }
        if self.value == NO_COUNT {
            self.value = self.next_value();
        }
    }

    // [[fill]align][+|-][#][0][width][.precision][type]
    unsafe fn options(&mut self) {
        if self.is_end() {
            return;
        }
        let character = plain_character(self.text, self.at);
        let has_fill =
            character.end < self.text.len() && align_flag(self.text[character.end]) != NO_ALIGN;
        if has_fill {
            self.fill = character.value;
            self.at = character.end;
        }
        if align_flag(self.now()) != NO_ALIGN {
            self.flags = align_flag(self.now());
            self.at += 1;
        }
        if self.accept(b'+') {
            self.flags |= PLUS_BIT;
        }
        if self.accept(b'-') {
            self.flags |= MINUS_BIT;
        }
        if self.accept(b'#') {
            self.flags |= OTHER_BIT;
        }
        // 0$ is the value 0
        let is_value = self.at + 1 < self.text.len() && self.text[self.at + 1] == b'$';
        let fills_with_zeros = !is_value && self.accept(b'0');
        if fills_with_zeros {
            self.flags |= ZERO_BIT;
        }
        self.is_width_value = self.is_named_count();
        self.width = self.read_count();
        if self.width != NO_COUNT {
            self.flags |= WIDTH_BIT;
        }
        if self.accept(b'.') {
            if self.accept(b'*') {
                self.is_precision_value = true;
                self.precision = self.next_value();
            } else {
                self.is_precision_value = self.is_named_count();
                self.precision = self.read_count();
            }
            if self.precision != NO_COUNT {
                self.flags |= PRECISION_BIT;
            }
        }
        let start = self.at;
        while self.now() != b'}' && self.now() != b' ' && self.now() != 0 {
            self.at += 1;
        }
        self.read_type(start);
    }

    // The word after : in {:?} or {:x} chooses the function that writes the value
    unsafe fn read_type(&mut self, start: usize) {
        let word = &self.text[start..self.at];
        if word.len() == 0 {
            return;
        }
        let last = word[word.len() - 1];
        if last == b'?' {
            self.function = b"new_debug";
            if word[0] == b'x' {
                self.flags |= LOWER_HEX_BIT;
            }
            if word[0] == b'X' {
                self.flags |= UPPER_HEX_BIT;
            }
            return;
        }
        self.function = match last {
            b'x' => b"new_lower_hex",
            b'X' => b"new_upper_hex",
            b'o' => b"new_octal",
            b'b' => b"new_binary",
            b'e' => b"new_lower_exp",
            b'E' => b"new_upper_exp",
            b'p' => b"new_pointer",
            _ => b"",
        };
        if self.function.len() == 0 {
            tree_fail(self.tree, b"unknown type in the text");
        }
    }

    // If the value n is a width or a precision. Reads all the text
    unsafe fn is_count(&mut self, number: u32) -> bool {
        let mut found = false;
        self.at = 0;
        self.next = 0;
        while self.at < self.text.len() {
            if self.character() == PLACEHOLDER {
                self.placeholder();
                let is_used = self.is_width_value && self.width == number
                    || self.is_precision_value && self.precision == number;
                if is_used {
                    found = true;
                }
            }
        }
        return found;
    }
}

impl Template {
    unsafe fn put(&mut self, byte: u32, size: usize) {
        write_number(self.text.add(self.length), byte as u64, size as u64);
        self.length += size;
    }

    // Write the size before each piece of the text
    unsafe fn end_piece(&mut self) {
        let mut left = self.length - self.piece;
        let copy = self.text.add(self.length + 16);
        copy_bytes(copy, self.text.add(self.piece), left as u64);
        self.length = self.piece;
        let mut from: usize = 0;
        while left > 0 {
            let mut size = left;
            if size > LONGEST_PIECE {
                size = LONGEST_PIECE;
                while *copy.add(from + size) & 0xC0 == 0x80 {
                    size -= 1;
                }
            }
            if size < LONG_PIECE {
                self.put(size as u32, 1);
            } else {
                self.put(LONG_PIECE as u32, 1);
                self.put(size as u32, 2);
            }
            copy_bytes(self.text.add(self.length), copy.add(from), size as u64);
            self.length += size;
            from += size;
            left -= size;
        }
    }
}

// Type in a module of a module of core
unsafe fn core_type_in(module: &[u8], inside: &[u8], name: &[u8]) -> u32 {
    let binding = find_binding(core_item(module, inside), TYPES, name_number(name));
    return bound_definition(binding);
}

// First tree of the next crate
unsafe fn crate_after(number: u32) -> u32 {
    return if number == CRATES_COUNT {
        TREES_COUNT + 1
    } else {
        crate_(number + 1).trees
    };
}

// Function of an impl of core, by a name that only one type has
unsafe fn core_method(name: &[u8]) -> u32 {
    let mut member_number = first_member_with_name(name_number(name));
    while member_number != 0 {
        let member = member_with_number(member_number);
        let is_method_of_core =
            tree(member.owner).kind == Node::Impl && member.tree < crate_after(find_crate(K_CORE));
        if is_method_of_core {
            return member.tree;
        }
        member_number = member.next;
    }
    stop_with_message(b"function of core not found");
    return 0;
}

impl Builder {
    // format_args!("{} {:>4}", a, b): make the arguments (address and function of each
    // value) and the template, the form in which core reads the text
    unsafe fn write_format(&mut self, value_tree: u32, target_place: u32) {
        let values = tree(tree(value_tree).first).next;
        let addresses = self.reserve_in_frame(patterns_count(values) as u64 * 8, 8);
        let mut index: u32 = 0;
        let mut current = values;
        while current != 0 {
            let slot = self.changed_place(format_value(current), false);
            let frame_place = self.reserve_in_frame(16, 8);
            self.write_address(&slot, frame_place);
            self.write_copy(addresses + index * 8, frame_place, 8);
            index += 1;
            current = tree(current).next;
        }
        let type_id = simple_type(TypeKind::Named, core_type_in(b"fmt", b"rt", b"Argument"), 0);
        let size = layout_of(type_id).size;
        let mut format = new_format(value_tree);
        let mut placeholders: u64 = 0;
        let mut i: usize = 0;
        while i < format.text.len() {
            if format.text[i] == b'{' {
                placeholders += 1;
            }
            i += 1;
        }
        // The value, the width and the precision
        let list = self.reserve_in_frame(size * placeholders * 3, 8);
        let text = new_memory(format.text.len() as u64 * 20 + 64, 1);
        let mut template = Template {
            text,
            length: 0,
            piece: 0,
            addresses,
            list,
            count: 0,
            kind: type_id,
            size: size as u32,
        };
        while format.at < format.text.len() {
            let letter = format.character();
            if letter != PLACEHOLDER {
                template.put(letter, 1);
            } else {
                format.placeholder();
                self.write_placeholder(&format, &mut template);
            }
        }
        // format_args_nl
        if tree(value_tree).flags & FLAG_STAR != 0 {
            template.put(b'\n' as u32, 1);
        }
        let result = self.type_before_changes(value_tree);
        let args = target_place + field_offset(result, 0, 1) as u32;
        if template.count == 0 {
            // Only a text, with its size
            self.write_number_at(args, (template.length as u64) << 1 | 1, 8);
        } else {
            template.end_piece();
            template.put(0, 1);
            self.emit_instruction(
                Op::Address,
                8,
                0,
                args,
                list,
                (size * placeholders * 3) as u32,
            );
        }
        self.memory_address(
            target_place + field_offset(result, 0, 0) as u32,
            text as u64,
        );
    }

    // Write one { } in the template: a byte that says what follows, then the flags, the
    // width, the precision and the number of the argument
    unsafe fn write_placeholder(&mut self, format: &Format, template: &mut Template) {
        template.end_piece();
        let has_flags = format.flags != NO_ALIGN || format.fill != b' ' as u32;
        let has_width = format.width != NO_COUNT;
        let has_precision = format.precision != NO_COUNT;
        let width = if format.is_width_value {
            self.format_argument(format.tree, template, format.width, b"from_usize")
        } else {
            format.width
        };
        let precision = if format.is_precision_value {
            self.format_argument(format.tree, template, format.precision, b"from_usize")
        } else {
            format.precision
        };
        let index = self.format_argument(format.tree, template, format.value, format.function);
        // The index is always written
        template.put(
            EVERY_PIECE
                | HAS_INDEX
                | has_flags as u32
                | (has_width as u32) << 1
                | (has_precision as u32) << 2
                | (format.is_width_value as u32) << 4
                | (format.is_precision_value as u32) << 5,
            1,
        );
        if has_flags {
            template.put(format.flags | format.fill, 4);
        }
        if has_width {
            template.put(width, 2);
        }
        if has_precision {
            template.put(precision, 2);
        }
        template.put(index, 2);
        template.piece = template.length;
    }

    // Add an Argument for the value n, and give its place in the list
    unsafe fn format_argument(
        &mut self,
        tree_id: u32,
        template: &mut Template,
        number: u32,
        function: &[u8],
    ) -> u32 {
        let value = child(tree_id, number + 1);
        let type_id = self.type_after_changes(format_value(value));
        let start = begin_arguments();
        push_argument(
            template.addresses + number * 8,
            type_of(TypeKind::Reference, 0, type_id),
        );
        let first = STACK_COUNT;
        if !same_text(function, b"from_usize") {
            push_type(type_id);
        }
        let method = new_type(TypeKind::FunctionItem, core_method(function), 0, first);
        self.call_function(
            method,
            start,
            template.list + template.count * template.size,
            template.kind,
        );
        template.count += 1;
        return template.count - 1;
    }
}

// Copyright (C) 2026 Eugenio BAYE

// format_args!("{} {:>4}", a, b): make a core::fmt::Arguments
//
// It has a list of Argument (the address of a value, and the function that writes it) and a
// template, the text in the form that core reads. core/src/fmt/mod.rs explains the template. Here
// it is:
//
//     0xC8, 0: write the argument 0
//     1, b" ": a text of 1 byte
//     0xCB, flags, 4, 1: write the argument 1, with the flags for > and the width 4
//     0: the end

// Flags of a placeholder
const PLUS_BIT: u32 = 0x200000;
const MINUS_BIT: u32 = 0x400000;
const OTHER_BIT: u32 = 0x800000;
const ZERO_BIT: u32 = 0x1000000;
const LOWER_HEX_BIT: u32 = 0x2000000;
const UPPER_HEX_BIT: u32 = 0x4000000;
const WIDTH_BIT: u32 = 0x8000000;
const PRECISION_BIT: u32 = 0x10000000;
const ALIGN_RIGHT: u32 = 0x20000000;
const ALIGN_CENTER: u32 = 0x40000000;
const NO_ALIGN: u32 = 0x60000000;

// The byte of a placeholder in the template: these two bits, and what follows
const IS_PLACEHOLDER: u32 = 0xC0;
const HAS_FLAGS: u32 = 1;
const HAS_WIDTH: u32 = 2;
const HAS_PRECISION: u32 = 4;
const HAS_INDEX: u32 = 8;
const IS_WIDTH_VALUE: u32 = 16;
const IS_PRECISION_VALUE: u32 = 32;

// A longer piece of text has its size in 2 bytes after this byte
const LONG_PIECE: usize = 128;
const LONGEST_PIECE: usize = 65535;
// Between the template and the copy of a piece, for the sizes that end_piece adds
const FREE_BYTES: usize = 16;
// The template of {} is longer than its text, and end_piece needs memory for its copy
const TEMPLATE_BYTES_FOR_ONE: u64 = 20;
const TEMPLATE_BYTES_MORE: u64 = 64;
// A placeholder can have a value, a width and a precision
const MOST_ARGUMENTS: u64 = 3;
const TEMPLATE_END: u32 = 0;
// In UTF-8, the bytes after the first one of a character are 10xxxxxx
const UTF8_KIND: u8 = 0xC0;
const UTF8_NEXT_BYTE: u8 = 0x80;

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
    argument_type: u32,
    argument_size: u32,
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
    // 0 after the end
    fn current_byte(&self) -> u8 {
        return if self.at < self.text.len() {
            self.text[self.at]
        } else {
            0
        };
    }

    fn accept(&mut self, character: u8) -> bool {
        if self.current_byte() != character {
            return false;
        }
        self.at += 1;
        return true;
    }

    fn is_end(&self) -> bool {
        return self.at >= self.text.len();
    }

    // The next byte of the text, or PLACEHOLDER after a { that starts one. {{ is the character {
    fn next_text_byte(&mut self) -> u32 {
        let byte = self.current_byte();
        self.at += 1;
        let starts_placeholder = byte == b'{' && !self.accept(b'{');
        if starts_placeholder {
            return PLACEHOLDER;
        }
        if byte == b'}' {
            // The second } of }}
            self.at += 1;
        }
        return byte as u32;
    }

    fn number(&mut self) -> u32 {
        let mut value: u32 = 0;
        while is_digit(self.current_byte()) {
            value = value * 10 + (self.current_byte() - b'0') as u32;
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
        if is_digit(self.current_byte()) {
            return self.number();
        }
        let start = self.at;
        while is_in_name(self.current_byte()) {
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
        return if is_digit(self.current_byte()) {
            self.number()
        } else {
            NO_COUNT
        };
    }

    // What is after {, up to }
    unsafe fn read_placeholder(&mut self) {
        self.value = self.read_value();
        self.flags = NO_ALIGN;
        self.fill = b' ' as u32;
        self.width = NO_COUNT;
        self.precision = NO_COUNT;
        self.is_width_value = false;
        self.is_precision_value = false;
        self.function = b"new_display";
        if self.accept(b':') {
            self.read_options();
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
    unsafe fn read_options(&mut self) {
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
        let align = align_flag(self.current_byte());
        if align != NO_ALIGN {
            self.flags = align;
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
        // In {:0$}, 0 is not a flag: the width is the value 0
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
            self.read_precision();
        }
        self.read_type();
    }

    // .5 or .name$, or .* for the next value
    unsafe fn read_precision(&mut self) {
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

    fn skip_word(&mut self) {
        let mut byte = self.current_byte();
        while byte != b'}' && byte != b' ' && byte != 0 {
            self.at += 1;
            byte = self.current_byte();
        }
    }

    // The last word, in {:?} or {:x}, chooses the function that writes the value
    unsafe fn read_type(&mut self) {
        let start = self.at;
        self.skip_word();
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

    // If a value is the width or the precision of a placeholder. Reads all the text
    unsafe fn is_count(&mut self, number: u32) -> bool {
        let mut found = false;
        self.at = 0;
        self.next = 0;
        while self.at < self.text.len() {
            if self.next_text_byte() == PLACEHOLDER {
                self.read_placeholder();
                let is_width = self.is_width_value && self.width == number;
                let is_precision = self.is_precision_value && self.precision == number;
                found |= is_width || is_precision;
            }
        }
        return found;
    }
}

impl Template {
    unsafe fn put(&mut self, number: u32, size: usize) {
        write_number(self.text.add(self.length), number as u64, size as u64);
        self.length += size;
    }

    // The text since the last placeholder is written without its size. Write it again, in pieces,
    // with the size before each piece
    unsafe fn end_piece(&mut self) {
        let mut left = self.length - self.piece;
        let mut copy = self.text.add(self.length + FREE_BYTES);
        copy_bytes(copy, self.text.add(self.piece), left as u64);
        self.length = self.piece;
        while left > 0 {
            let size = size_of_piece(copy, left);
            if size < LONG_PIECE {
                self.put(size as u32, 1);
            } else {
                self.put(LONG_PIECE as u32, 1);
                self.put(size as u32, 2);
            }
            copy_bytes(self.text.add(self.length), copy, size as u64);
            self.length += size;
            copy = copy.add(size);
            left -= size;
        }
    }
}

// A piece cannot end inside a character
unsafe fn size_of_piece(text: *mut u8, left: usize) -> usize {
    if left <= LONGEST_PIECE {
        return left;
    }
    let mut size = LONGEST_PIECE;
    while *text.add(size) & UTF8_KIND == UTF8_NEXT_BYTE {
        size -= 1;
    }
    return size;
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

// The count of {, that is enough even if some are {{
fn most_placeholders(text: &[u8]) -> u64 {
    let mut count: u64 = 0;
    let mut i: usize = 0;
    while i < text.len() {
        count += (text[i] == b'{') as u64;
        i += 1;
    }
    return count;
}

impl Builder {
    unsafe fn write_format(&mut self, value_tree: u32, target_place: u32) {
        let values = tree(tree(value_tree).first).next;
        let addresses = self.write_addresses_of_values(values);
        let argument_type =
            simple_type(TypeKind::Named, core_type_in(b"fmt", b"rt", b"Argument"), 0);
        let argument_size = layout_of(argument_type).size;
        let mut format = new_format(value_tree);
        let list_size = argument_size * most_placeholders(format.text) * MOST_ARGUMENTS;
        let list = self.reserve_in_frame(list_size, 8);
        let template_size = format.text.len() as u64 * TEMPLATE_BYTES_FOR_ONE + TEMPLATE_BYTES_MORE;
        let mut template = Template {
            text: new_memory(template_size, 1),
            length: 0,
            piece: 0,
            addresses,
            list,
            count: 0,
            argument_type,
            argument_size: argument_size as u32,
        };
        self.write_template(&mut format, &mut template);
        let result = self.type_before_changes(value_tree);
        let text_place = place_of_field(target_place, result, 0, 0);
        let list_place = place_of_field(target_place, result, 0, 1);
        if template.count == 0 {
            // Only a text: its size is in place of the address of the list, with a 1 after it
            let size_and_one = ((template.length as u64) << 1) | 1;
            self.write_number_at(list_place, size_and_one, 8);
        } else {
            template.end_piece();
            template.put(TEMPLATE_END, 1);
            self.emit_instruction(Op::Address, 8, 0, list_place, list, list_size as u32);
        }
        self.memory_address(text_place, template.text as u64);
    }

    // Write the addresses of the values side by side. Gives their place in the frame
    unsafe fn write_addresses_of_values(&mut self, values: u32) -> u32 {
        let addresses = self.reserve_in_frame(patterns_count(values) as u64 * 8, 8);
        let mut address_place = addresses;
        let mut current = values;
        while current != 0 {
            let slot = self.changed_place(format_value(current), false);
            // The address can have a length or a table after it, that is not needed
            let whole_address = self.reserve_in_frame(16, 8);
            self.write_address(&slot, whole_address);
            self.write_copy(address_place, whole_address, 8);
            address_place += 8;
            current = tree(current).next;
        }
        return addresses;
    }

    unsafe fn write_template(&mut self, format: &mut Format, template: &mut Template) {
        while !format.is_end() {
            let byte = format.next_text_byte();
            if byte == PLACEHOLDER {
                format.read_placeholder();
                self.write_placeholder(format, template);
            } else {
                template.put(byte, 1);
            }
        }
        let is_format_args_nl = tree(format.tree).flags & FLAG_STAR != 0;
        if is_format_args_nl {
            template.put(b'\n' as u32, 1);
        }
    }

    // Write one { } in the template: a byte that says what follows, then the flags, the
    // width, the precision and the number of the argument
    unsafe fn write_placeholder(&mut self, format: &Format, template: &mut Template) {
        template.end_piece();
        let mut width = format.width;
        let mut precision = format.precision;
        // The index is always written
        let mut what_follows = IS_PLACEHOLDER | HAS_INDEX;
        let has_flags = format.flags != NO_ALIGN || format.fill != b' ' as u32;
        if has_flags {
            what_follows |= HAS_FLAGS;
        }
        if format.width != NO_COUNT {
            what_follows |= HAS_WIDTH;
        }
        if format.precision != NO_COUNT {
            what_follows |= HAS_PRECISION;
        }
        if format.is_width_value {
            what_follows |= IS_WIDTH_VALUE;
            width = self.format_argument(format.tree, template, format.width, b"from_usize");
        }
        if format.is_precision_value {
            what_follows |= IS_PRECISION_VALUE;
            precision =
                self.format_argument(format.tree, template, format.precision, b"from_usize");
        }
        let index = self.format_argument(format.tree, template, format.value, format.function);
        template.put(what_follows, 1);
        if has_flags {
            template.put(format.flags | format.fill, 4);
        }
        if format.width != NO_COUNT {
            template.put(width, 2);
        }
        if format.precision != NO_COUNT {
            template.put(precision, 2);
        }
        template.put(index, 2);
        template.piece = template.length;
    }

    // Add an Argument for a value, and give its place in the list
    unsafe fn format_argument(
        &mut self,
        tree_id: u32,
        template: &mut Template,
        number: u32,
        function: &[u8],
    ) -> u32 {
        // The first child is the text
        let value = child(tree_id, number + 1);
        let type_id = self.type_after_changes(format_value(value));
        let start = begin_arguments();
        let address_place = template.addresses + number * 8;
        push_argument(address_place, type_of(TypeKind::Reference, 0, type_id));
        let first = STACK_COUNT;
        let is_generic = !same_text(function, b"from_usize");
        if is_generic {
            push_type(type_id);
        }
        let method = new_type(TypeKind::FunctionItem, core_method(function), 0, first);
        let index = template.count;
        let argument_place = template.list + index * template.argument_size;
        self.call_function(method, start, argument_place, template.argument_type);
        template.count += 1;
        return index;
    }
}

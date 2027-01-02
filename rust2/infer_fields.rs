// Copyright (C) 2026 Eugenio BAYE

// Types of a.name, of a.0, and of Name { a: 1, ..other }

// If a step of a path has <...>
unsafe fn has_generic_arguments(segment: u32) -> bool {
    return tree(tree(segment).first).kind == Node::GenericArguments;
}

// How many * can be added to find a field or a method
const MOST_DEREFS_OF_NAME: u8 = 20;

impl Body {
    // value.name, or value.place if name is 0. If the type has no such field, try *value
    unsafe fn infer_field(&self, value_tree: u32, value_type: u32, name: u32, place: u32) -> u32 {
        let mut type_id = known_after_work(value_type);
        let mut derefs: u8 = 0;
        while type_id != 0 && derefs < MOST_DEREFS_OF_NAME {
            let found = field_type(type_id, name, place, self.module);
            if found != 0 {
                set_derefs_count_of(value_tree, derefs);
                return without_trait_names(found);
            }
            type_id = type_after_deref(type_id);
            derefs += 1;
        }
        // A macro can use private fields
        let found = field_type(resolve_variable(value_type), name, place, 0);
        if found != 0 {
            return without_trait_names(found);
        }
        wrong_type(value_tree, value_type, 0);
        return new_variable(ANY);
    }

    // a.0. The source a.0.1 has the token 0.1, which looks like a float: node.other says which part
    // of it is the number
    unsafe fn infer_tuple_field(&mut self, value_tree: u32) -> u32 {
        let node = tree(value_tree);
        let text = token_text(token(node.value as usize));
        let mut start: usize = 0;
        let mut end = text.len();
        let has_two_numbers = node.other != 0;
        if has_two_numbers {
            let mut dot: usize = 0;
            while text[dot] != b'.' {
                dot += 1;
            }
            let is_first_number = node.other == 1;
            if is_first_number {
                end = dot;
            } else {
                start = dot + 1;
            }
        }
        let place = integer_value(&text[start..end]).low as u32;
        let value_type = self.infer_value(node.first, 0);
        return self.infer_field(node.first, value_type, 0, place);
    }

    // Fields of the struct or of the variant of a Path. The type is in STRUCT_TYPE
    unsafe fn struct_path(&mut self, path: u32) -> u32 {
        let node = tree(path);
        if is_path_to(node, Def::Variant) {
            STRUCT_TYPE = self.variant_type(path, definition(node.other).parent);
            return fields_of(node.other);
        }
        IN_VALUE = true;
        let has_one_step = node.kind == Node::Path && node.rest == 1;
        if has_one_step {
            let variant = self.variant_of_path(path);
            if variant != 0 {
                IN_VALUE = false;
                return fields_of(variant);
            }
        }
        STRUCT_TYPE = self.settled_path(path);
        IN_VALUE = false;
        if type_(STRUCT_TYPE).kind != TypeKind::Named {
            return 0;
        }
        return fields_of(type_(STRUCT_TYPE).subject);
    }

    // The variant that Self::Variant means, or 0. The enum is in STRUCT_TYPE
    unsafe fn variant_of_path(&mut self, path: u32) -> u32 {
        let node = tree(path);
        let name = tree(node.last).value;
        let steps_to_do = node.rest;
        let mut step = node.first;
        while tree(step).next != node.last && step != node.last {
            step = tree(step).next;
        }
        // Without its last step for a moment, the path is the enum
        let after_enum = tree(step).next;
        tree(step).next = 0;
        node.rest = 0;
        let type_id = self.settled_path(path);
        tree(step).next = after_enum;
        node.rest = steps_to_do;
        if !is_named(type_(type_id), Def::Enum) {
            return 0;
        }
        let binding = find_binding(type_(type_id).subject, TYPES, name);
        if binding == 0 {
            return 0;
        }
        STRUCT_TYPE = type_id;
        return bound_definition(binding);
    }

    // Enum of a path to a variant: the arguments are before the name in Option::<u8>::None, or
    // after it in None::<u8>
    unsafe fn variant_type(&mut self, path: u32, meaning: u32) -> u32 {
        let last = tree(path).last;
        let mut segment = last;
        if !has_generic_arguments(last) {
            let mut step = tree(path).first;
            while step != last {
                segment = step;
                step = tree(step).next;
            }
            if !has_generic_arguments(segment) {
                segment = last;
            }
        }
        let start = STACK_COUNT;
        self.push_value_arguments(definition(meaning).tree, segment, start);
        let named = new_type(TypeKind::Named, meaning, 0, start);
        return without_trait_names(with_new_variables(named));
    }

    // Name { a: 1, ..other }
    unsafe fn type_of_struct_value(&mut self, value_tree: u32) -> u32 {
        let fields = self.struct_path(tree(value_tree).first);
        set_used_by_tree(value_tree, fields);
        let type_id = STRUCT_TYPE;
        if type_(type_id).kind == TypeKind::Named {
            self.add_waits(type_tree(type_id), type_id);
        }
        return type_id;
    }

    unsafe fn infer_struct_value(&mut self, value_tree: u32, wanted_type: u32) -> u32 {
        let path = tree(value_tree).first;
        let type_id = self.type_of_struct_value(value_tree);
        let fields = used_by_tree(value_tree);
        if wanted_type != 0 {
            try_unify(type_id, wanted_type);
        }
        let mut part = tree(path).next;
        while part != 0 {
            if tree(part).kind == Node::StructField {
                self.infer_struct_field(part, fields, type_id);
            } else if is_written(part) {
                // other in ..other
                self.infer_value_as(part, type_id);
            }
            part = tree(part).next;
        }
        return type_id;
    }

    // name: value, in the value of a struct
    unsafe fn infer_struct_field(&mut self, field_value: u32, fields: u32, struct_type: u32) {
        let field_type = self.type_of_written_field(field_value, fields, struct_type);
        self.infer_value_as(tree(field_value).first, field_type);
    }

    // The type of the field in name: value. Any type if the struct does not have it
    unsafe fn type_of_written_field(&self, field_value: u32, fields: u32, struct_type: u32) -> u32 {
        let mut field: u32 = 0;
        if fields != 0 {
            field = named_field(fields, tree(field_value).value, 0);
        }
        if field == 0 {
            wrong_type(field_value, struct_type, 0);
            return new_variable(ANY);
        }
        return without_trait_names(type_of_field(field, struct_type));
    }
}

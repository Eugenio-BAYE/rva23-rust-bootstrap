// Copyright (C) 2026 Eugenio BAYE

// Types of a.name, of a.0, and of Name { a: 1, ..other }

impl Body {
    unsafe fn infer_field(&self, value_tree: u32, base: u32, name: u32, place: u32) -> u32 {
        let mut type_id = known_after_work(base);
        let mut steps: u32 = 0;
        while type_id != 0 && steps < 20 {
            let found = field_type(type_id, name, place, self.module);
            if found != 0 {
                set_derefs_count_of(value_tree, steps as u8);
                return without_trait_names(found);
            }
            type_id = type_after_deref(type_id);
            steps += 1;
        }
        // A macro can use private fields
        let found = field_type(resolve_variable(base), name, place, 0);
        if found != 0 {
            return without_trait_names(found);
        }
        wrong_type(value_tree, base, 0);
        return new_variable(ANY);
    }

    unsafe fn infer_tuple_field(&mut self, value_tree: u32) -> u32 {
        let node = tree(value_tree);
        let text = token_text(token(node.value as usize));
        let mut start: usize = 0;
        let mut end = text.len();
        if node.other != 0 {
            let mut dot: usize = 0;
            while text[dot] != b'.' {
                dot += 1;
            }
            if node.other == 1 {
                end = dot;
            } else {
                start = dot + 1;
            }
        }
        let mut index: u32 = 0;
        while start < end {
            index = index * 10 + (text[start] - b'0') as u32;
            start += 1;
        }
        let base = self.infer_value(node.first, 0);
        return self.infer_field(node.first, base, 0, index);
    }

    // Fields of the struct or of the variant of a Path. The type is in STRUCT_TYPE
    unsafe fn struct_path(&mut self, path: u32) -> u32 {
        let node = tree(path);
        let is_enum_variant = is_path_to(node, Def::Variant);
        if is_enum_variant {
            STRUCT_TYPE = self.variant_type(path, definition(node.other).parent);
            return fields_of(node.other);
        }
        IN_VALUE = true;
        // Self::Variant
        let has_one_step = node.kind == Node::Path && node.rest == 1;
        if has_one_step {
            let name = tree(node.last).value;
            let before = tree(path).rest;
            let mut step = node.first;
            while tree(step).next != node.last && step != node.last {
                step = tree(step).next;
            }
            let next = tree(step).next;
            tree(step).next = 0;
            tree(path).rest = 0;
            let written = path_type(path, self.item);
            let type_id = without_trait_names(with_new_variables(written));
            tree(step).next = next;
            tree(path).rest = before;
            if is_named(type_(type_id), Def::Enum) {
                let binding = find_binding(type_(type_id).subject, TYPES, name);
                if binding != 0 {
                    IN_VALUE = false;
                    STRUCT_TYPE = type_id;
                    return fields_of(bound_definition(binding));
                }
            }
        }
        let type_id = without_trait_names(with_new_variables(path_type(path, self.item)));
        IN_VALUE = false;
        STRUCT_TYPE = type_id;
        if type_(type_id).kind != TypeKind::Named {
            return 0;
        }
        return fields_of(type_(type_id).subject);
    }

    // Enum of a path to a variant: the arguments are before or after the name
    unsafe fn variant_type(&mut self, path: u32, meaning: u32) -> u32 {
        let last = tree(path).last;
        let mut segment = last;
        let has_no_arguments = tree(tree(last).first).kind != Node::GenericArguments;
        if has_no_arguments {
            let mut step = tree(path).first;
            while step != last {
                segment = step;
                step = tree(step).next;
            }
            let are_arguments_missing = tree(tree(segment).first).kind != Node::GenericArguments;
            if are_arguments_missing {
                segment = last;
            }
        }
        let start = STACK_COUNT;
        IN_VALUE = true;
        push_arguments(definition(meaning).tree, segment, start, false, self.item);
        IN_VALUE = false;
        let named = new_type(TypeKind::Named, meaning, 0, start);
        return without_trait_names(with_new_variables(named));
    }

    // Name { a: 1, ..other }
    unsafe fn infer_struct_value(&mut self, value_tree: u32, wanted_type: u32) -> u32 {
        let path = tree(value_tree).first;
        let fields = self.struct_path(path);
        set_used_by_tree(value_tree, fields);
        let type_id = STRUCT_TYPE;
        if type_(type_id).kind == TypeKind::Named {
            self.add_waits(definition(type_(type_id).subject).tree, type_id);
        }
        if wanted_type != 0 {
            let before = TRAIL_COUNT;
            if !make_types_equal(type_id, wanted_type) {
                go_back(before);
            }
        }
        let mut field = tree(path).next;
        while field != 0 {
            if tree(field).kind == Node::StructField {
                let one = if fields == 0 {
                    0
                } else {
                    named_field(fields, tree(field).value, 0)
                };
                if one == 0 {
                    wrong_type(field, type_id, 0);
                    self.infer_value(tree(field).first, 0);
                } else {
                    let field_type = without_trait_names(type_of_field(one, type_id));
                    self.infer_value_as(tree(field).first, field_type);
                }
            } else if tree(field).kind != Node::Nothing {
                self.infer_value_as(field, type_id);
            }
            field = tree(field).next;
        }
        return type_id;
    }
}

// Copyright (C) 2026 Eugenio BAYE

// Types in a = b, also with several places at the left: (a, .., b) = c

impl Body {
    unsafe fn assign_type(&mut self, value_tree: u32) -> u32 {
        let left = tree(value_tree).first;
        let right = child(value_tree, RIGHT_VALUE);
        if tree(left).kind == Node::AnyPlace {
            self.infer_value(right, 0);
            return UNIT;
        }
        if self.has_rest_place(left) {
            let whole_type = self.infer_value(right, 0);
            self.places_type(left, whole_type);
            return UNIT;
        }
        let type_id = self.infer_value(left, 0);
        self.infer_value_as(right, type_id);
        return UNIT;
    }

    // If .. is in the places at the left of =, like in (a, .., b) = t
    unsafe fn has_rest_place(&self, value_tree: u32) -> bool {
        let node = tree(value_tree);
        let is_list = node.kind == Node::Tuple
            || node.kind == Node::Array
            || node.kind == Node::Call
            || node.kind == Node::StructValue
            || node.kind == Node::StructField
            || node.kind == Node::Paren;
        if !is_list {
            return false;
        }
        let mut current = node.first;
        while current != 0 {
            let has_rest = is_rest_place(current) || self.has_rest_place(current);
            if has_rest {
                return true;
            }
            current = tree(current).next;
        }
        return false;
    }

    // Give the type to the places at the left of =
    unsafe fn places_type(&mut self, value_tree: u32, type_id: u32) {
        let node = tree(value_tree);
        match node.kind {
            Node::AnyPlace => {}
            Node::Paren => self.places_type(node.first, type_id),
            Node::Tuple => {
                let whole = known_after_work(type_id);
                if type_(whole).kind != TypeKind::Tuple {
                    wrong_type(value_tree, type_id, 0);
                    return;
                }
                self.parts_type(node.first, whole, 0, type_(whole).count);
            }
            Node::Array => {
                let whole = known_after_work(type_id);
                if type_(whole).kind != TypeKind::Array {
                    wrong_type(value_tree, type_id, 0);
                    return;
                }
                self.items_type(node.first, type_part(whole, INSIDE_TYPE));
            }
            Node::Call => {
                let constructor = self.infer_value(node.first, 0);
                if !is_constructor(type_(constructor)) {
                    wrong_type(value_tree, type_id, 0);
                    return;
                }
                let meaning = type_(constructor).subject;
                let fields = fields_of(meaning);
                let whole = constructor_type(meaning, constructor);
                make_types_equal(whole, type_id);
                let first_place = tree(node.first).next;
                self.parts_type(first_place, whole, fields, children_count(fields));
            }
            Node::StructValue => self.fields_type(value_tree, type_id),
            _ => {
                let place_type = self.infer_value(value_tree, 0);
                make_types_equal(place_type, type_id);
            }
        }
    }

    // The places in Name { field: place, .. }
    unsafe fn fields_type(&mut self, value_tree: u32, type_id: u32) {
        let path = tree(value_tree).first;
        let whole = self.type_of_struct_value(value_tree);
        make_types_equal(whole, type_id);
        let mut part = tree(path).next;
        while part != 0 {
            if tree(part).kind == Node::StructField {
                let field_type = self.type_of_written_field(part, used_by_tree(value_tree), whole);
                self.places_type(tree(part).first, field_type);
            }
            part = tree(part).next;
        }
    }

    // The places of an array have the same type
    unsafe fn items_type(&mut self, first: u32, item_type: u32) {
        let mut current = first;
        while current != 0 {
            if !is_rest_place(current) {
                self.places_type(current, item_type);
            }
            current = tree(current).next;
        }
    }

    // The same for the places of a tuple, or of the fields of a struct if fields is not 0
    unsafe fn parts_type(&mut self, first: u32, whole: u32, fields: u32, total: u32) {
        let count = places_count(first);
        let mut index: u32 = 0;
        let mut current = first;
        while current != 0 {
            if is_rest_place(current) {
                // .. stands for all the parts that the other places do not take
                index = total - (count - index);
            } else {
                let type_id = if fields == 0 {
                    type_part(whole, index)
                } else {
                    let field = named_field(fields, 0, index);
                    without_trait_names(type_of_field(field, whole))
                };
                self.places_type(current, type_id);
                index += 1;
            }
            current = tree(current).next;
        }
    }
}

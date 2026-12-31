// Copyright (C) 2026 Eugenio BAYE

// Types in a = b, also with several places at the left: (a, .., b) = c

impl Body {
    unsafe fn assign_type(&mut self, value_tree: u32) -> u32 {
        let node = tree(value_tree);
        if tree(node.first).kind == Node::AnyPlace {
            self.infer_value(child(value_tree, RIGHT_VALUE), 0);
            return UNIT;
        }
        if self.has_rest_place(node.first) {
            let whole = self.infer_value(child(value_tree, RIGHT_VALUE), 0);
            self.places_type(node.first, whole);
            return UNIT;
        }
        let type_id = self.infer_value(node.first, 0);
        self.infer_value_as(child(value_tree, RIGHT_VALUE), type_id);
        return UNIT;
    }

    // If .. is in the places at the left of =, like in (a, .., b) = t
    unsafe fn has_rest_place(&self, value_tree: u32) -> bool {
        let node = tree(value_tree);
        let is_list = node.kind == Node::Tuple
            || node.kind == Node::Array
            || node.kind == Node::Call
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
                let is_constructor = is_constructor(type_(constructor));
                if !is_constructor {
                    wrong_type(value_tree, type_id, 0);
                    return;
                }
                let fields = fields_of(type_(constructor).subject);
                let own = constructor_type(type_(constructor).subject, constructor);
                make_types_equal(own, type_id);
                self.parts_type(tree(node.first).next, own, fields, fields_count(fields));
            }
            _ => {
                let own = self.infer_value(value_tree, 0);
                make_types_equal(own, type_id);
            }
        }
    }

    unsafe fn items_type(&mut self, first: u32, item: u32) {
        let mut current = first;
        while current != 0 {
            if !is_rest_place(current) {
                self.places_type(current, item);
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
                index = total - (count - index);
            } else {
                let type_id = if fields == 0 {
                    type_part(whole, index)
                } else {
                    without_trait_names(type_of_field(named_field(fields, 0, index), whole))
                };
                self.places_type(current, type_id);
                index += 1;
            }
            current = tree(current).next;
        }
    }
}

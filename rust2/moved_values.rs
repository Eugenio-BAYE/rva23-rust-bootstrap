// Copyright (C) 2026 Eugenio BAYE

// Which values are already moved, so that they are not dropped
//
// The move can be in only one branch of an if. Then only the program that runs knows if
// it happened: a flag of one byte in the frame is 1 if the value is moved, and the drop
// reads it. A part of a variable can also move alone, like a.b: each part that moves has
// its Path, and its own flag.

// Numbers of places in the frame from here are flags: 1 if a value is moved
const FLAG_START: u32 = 0x80000000;

// What the byte of a flag says
const STILL_HERE: u64 = 0;
const MOVED: u64 = 1;

// A variable, or a part of one that can be moved alone. After "let b = a.x;", a has a Path, and its
// first child is the Path of a.x
struct Path {
    // Variant and number of the field, or BOX_INSIDE
    key: u32,
    first: u32,
    next: u32,
    // Place of its flag in the frame, 0 if this part never moves
    flag: u32,
    // Place + 1 of the capture of a closure that has exactly this part
    capture: u32,
}

const BOX_INSIDE: u32 = 0xffffffff;

impl Builder {
    unsafe fn path_with_number(&self, path: u32) -> &mut Path {
        return &mut *self.paths.add(path as usize);
    }

    unsafe fn new_path(&mut self, key: u32) -> u32 {
        self.paths_count += 1;
        *self.path_with_number(self.paths_count) = Path {
            key,
            first: 0,
            next: 0,
            flag: 0,
            capture: 0,
        };
        return self.paths_count;
    }

    // Path of a variable, or of a temporary value that is known by its tree
    unsafe fn root_path(&mut self, tree_id: u32) -> u32 {
        let known_path = *self.roots.add(tree_id as usize);
        if known_path != 0 {
            return known_path;
        }
        let path = self.new_path(0);
        *self.roots.add(tree_id as usize) = path;
        *self.used_roots.add(self.used_roots_count) = tree_id;
        self.used_roots_count += 1;
        return path;
    }

    unsafe fn child_path(&mut self, parent: u32, key: u32) -> u32 {
        if parent == 0 {
            return 0;
        }
        let mut current = self.path_with_number(parent).first;
        while current != 0 {
            if self.path_with_number(current).key == key {
                return current;
            }
            current = self.path_with_number(current).next;
        }
        let path = self.new_path(key);
        self.path_with_number(path).next = self.path_with_number(parent).first;
        self.path_with_number(parent).first = path;
        return path;
    }

    unsafe fn flag_for(&mut self, path: u32) -> u32 {
        if self.path_with_number(path).flag == 0 {
            self.add_flag(path);
            self.has_new_flag = true;
        }
        return self.path_with_number(path).flag;
    }

    unsafe fn add_flag(&mut self, path: u32) {
        self.path_with_number(path).flag = FLAG_START + self.flags_count;
        self.flags_count += 1;
    }

    // If this value, or a part of it, can move
    unsafe fn has_flags(&self, path: u32) -> bool {
        return self.path_with_number(path).flag != 0 || self.has_flags_inside(path);
    }

    unsafe fn has_flags_inside(&self, path: u32) -> bool {
        let mut current = self.path_with_number(path).first;
        while current != 0 {
            if self.has_flags(current) {
                return true;
            }
            current = self.path_with_number(current).next;
        }
        return false;
    }

    // Nothing is moved now
    unsafe fn reset_flags(&mut self, path: u32) {
        let flag = self.path_with_number(path).flag;
        if flag != 0 {
            self.write_number_at(flag, STILL_HERE, 1);
        }
        let mut current = self.path_with_number(path).first;
        while current != 0 {
            self.reset_flags(current);
            current = self.path_with_number(current).next;
        }
    }

    // The value moves to another place: this one must not drop it
    unsafe fn move_out(&mut self, slot: &Slot) {
        let stays_here = slot.path == 0 || !needs_drop(slot.type_id);
        if stays_here {
            return;
        }
        let flag = self.flag_for(slot.path);
        self.write_number_at(flag, MOVED, 1);
    }
}

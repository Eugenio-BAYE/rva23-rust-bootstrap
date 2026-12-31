// Copyright (C) 2026 Eugenio BAYE

// Which values are already moved, so that they are not dropped
//
// The move can be in only one branch of an if. Then only the program that runs knows if
// it happened: a flag of one byte in the frame is 1 if the value is moved, and the drop
// reads it. A part of a variable can also move alone, like a.b: each part that moves has
// its Path, and its own flag.

// Numbers of places in the frame from here are flags: 1 if a value is moved
const FLAG_START: u32 = 0x80000000;

// A variable, or a part of one that can be moved alone
struct Path {
    // Variant and number of the field, or BOX_INSIDE
    key: u32,
    first: u32,
    next: u32,
    flag: u32,
    // Place + 1 of the capture of a closure that has exactly this part
    capture: u32,
}

const BOX_INSIDE: u32 = 0xffffffff;

impl Builder {
    unsafe fn new_path(&mut self, key: u32) -> u32 {
        self.paths_count += 1;
        *self.paths.add(self.paths_count as usize) = Path {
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
        let old = *self.roots.add(tree_id as usize);
        if old != 0 {
            return old;
        }
        let new_one = self.new_path(0);
        *self.roots.add(tree_id as usize) = new_one;
        *self.used_roots.add(self.used_roots_count) = tree_id;
        self.used_roots_count += 1;
        return new_one;
    }

    unsafe fn child_path(&mut self, parent: u32, key: u32) -> u32 {
        if parent == 0 {
            return 0;
        }
        let mut current = (*self.paths.add(parent as usize)).first;
        while current != 0 {
            if (*self.paths.add(current as usize)).key == key {
                return current;
            }
            current = (*self.paths.add(current as usize)).next;
        }
        let new_one = self.new_path(key);
        (*self.paths.add(new_one as usize)).next = (*self.paths.add(parent as usize)).first;
        (*self.paths.add(parent as usize)).first = new_one;
        return new_one;
    }

    unsafe fn flag_for(&mut self, path: u32) -> u32 {
        let path_info = &mut *self.paths.add(path as usize);
        if path_info.flag == 0 {
            path_info.flag = FLAG_START + self.flags_count;
            self.flags_count += 1;
            self.has_new_flag = true;
        }
        return path_info.flag;
    }

    unsafe fn has_flags(&self, path: u32) -> bool {
        let path_info = &*self.paths.add(path as usize);
        if path_info.flag != 0 {
            return true;
        }
        return self.has_flags_inside(path);
    }

    unsafe fn has_flags_inside(&self, path: u32) -> bool {
        let mut current = (*self.paths.add(path as usize)).first;
        while current != 0 {
            if self.has_flags(current) {
                return true;
            }
            current = (*self.paths.add(current as usize)).next;
        }
        return false;
    }

    // Nothing is moved now
    unsafe fn reset_flags(&mut self, path: u32) {
        let flag = (*self.paths.add(path as usize)).flag;
        if flag != 0 {
            self.write_number_at(flag, 0, 1);
        }
        let mut current = (*self.paths.add(path as usize)).first;
        while current != 0 {
            self.reset_flags(current);
            current = (*self.paths.add(current as usize)).next;
        }
    }

    unsafe fn move_out(&mut self, slot: &Slot) {
        let stays_here = slot.path == 0 || !needs_drop(slot.type_id);
        if stays_here {
            return;
        }
        let flag = self.flag_for(slot.path);
        self.write_number_at(flag, 1, 1);
    }
}

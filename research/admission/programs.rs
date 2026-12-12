// SPDX-License-Identifier: MIT
pub const PROGRAMS: [(&str, &str); 2] = [("lock", "authorize"), ("binding", "verify")];
pub const MODES: [(&str, [usize; 2]); 4] =
    [("original", [0, 1]), ("cellscript", [2, 3]), ("native-lock", [2, 1]), ("native-type", [0, 3])];

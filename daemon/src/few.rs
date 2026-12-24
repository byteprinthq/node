//! Lists for an answer. Names and numbers in them come from servers, archives and other machines, so each list has an end, in
//! entries and in bytes, and says how many more there were.
use serde_json::Value;

/// Bytes of one list. The panel takes 16 MB of an answer, and an answer has a few lists.
pub const LIST: usize = 4 * 1024 * 1024;

pub struct Few<T> {
    pub items: Vec<T>,
    most: usize,
    left: usize,
    pub more: u64,
}

impl<T> Few<T> {
    pub fn new(most: usize) -> Self {
        Self { items: Vec::new(), most, left: LIST, more: 0 }
    }

    /// `bytes` is what its texts have. Once one did not fit, none does: a list with holes would look like a whole one.
    pub fn add(&mut self, item: T, bytes: usize) {
        // JSON writes some signs with six letters, and every entry has names and quotes around it.
        let bytes = bytes * 2 + 100;
        if self.more == 0 && self.items.len() < self.most && bytes <= self.left {
            self.left -= bytes;
            self.items.push(item);
        } else {
            self.more += 1;
        }
    }

    pub fn is_full(&self) -> bool {
        self.more > 0 || self.items.len() >= self.most
    }

    /// Everything that was added, also what is not named.
    pub fn count(&self) -> u64 {
        self.items.len() as u64 + self.more
    }
}

/// For lists that are there already.
pub fn few(all: Vec<Value>, most: usize) -> Few<Value> {
    let mut few = Few::new(most);
    for one in all {
        let bytes = one.to_string().len() / 2;
        few.add(one, bytes);
    }
    few
}

/// The start of a text, at most so many bytes, and never half a letter.
pub fn cut(text: &str, most: usize) -> &str {
    let mut end = text.len().min(most);
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    &text[..end]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_end() {
        let mut few = Few::new(3);
        (0..5).for_each(|n| few.add(n, 1));
        assert_eq!((few.items.as_slice(), few.more, few.count(), few.is_full()), (&[0, 1, 2][..], 2, 5, true));
        let mut few = Few::new(1000);
        (0..5).for_each(|_| few.add((), LIST / 5));
        assert_eq!((few.items.len(), few.more), (2, 3));
        assert_eq!((cut("aäb", 2), cut("aäb", 3), cut("a", 9)), ("a", "aä", "a"));
    }
}

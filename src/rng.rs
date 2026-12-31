//! Port of .NET's seeded `System.Random`, so a seed name gives the same result it did in the old client.

pub struct Random {
    seeds: [i32; 56],
    next: usize,
    nextp: usize,
}

impl Random {
    pub fn new(seed: i32) -> Self {
        let mut s = [0i32; 56];
        let mut mj = 161_803_398i32.wrapping_sub(seed.checked_abs().unwrap_or(i32::MAX));
        s[55] = mj;
        let mut mk = 1i32;
        let mut ii = 0;
        for _ in 1..55 {
            ii = (ii + 21) % 55;
            s[ii] = mk;
            mk = mj.wrapping_sub(mk);
            if mk < 0 {
                mk = mk.wrapping_add(i32::MAX);
            }
            mj = s[ii];
        }
        for _ in 1..5 {
            for i in 1..56 {
                let n = if i + 30 >= 55 { i + 30 - 55 } else { i + 30 };
                s[i] = s[i].wrapping_sub(s[1 + n]);
                if s[i] < 0 {
                    s[i] = s[i].wrapping_add(i32::MAX);
                }
            }
        }
        Self { seeds: s, next: 0, nextp: 21 }
    }

    pub fn from_name(name: &str) -> Self {
        let hash = name.encode_utf16().fold(0i64, |h, c| h.wrapping_mul(31).wrapping_add(c as i64));
        Self::new(hash as i32)
    }

    pub fn next(&mut self) -> i32 {
        self.next = if self.next + 1 >= 56 { 1 } else { self.next + 1 };
        self.nextp = if self.nextp + 1 >= 56 { 1 } else { self.nextp + 1 };
        let mut v = self.seeds[self.next].wrapping_sub(self.seeds[self.nextp]);
        if v == i32::MAX {
            v -= 1;
        }
        if v < 0 {
            v = v.wrapping_add(i32::MAX);
        }
        self.seeds[self.next] = v;
        v
    }

    /// `lo..hi`, or `lo` when the range is empty.
    pub fn range(&mut self, lo: i32, hi: i32) -> i32 {
        let sample = self.next() as f64 * (1.0 / i32::MAX as f64);
        (sample * (hi as i64 - lo as i64).max(0) as f64) as i32 + lo
    }

    pub fn index(&mut self, len: usize) -> usize {
        self.range(0, len as i32) as usize
    }

    pub fn shuffle<T>(&mut self, list: &mut [T]) {
        for n in (1..list.len()).rev() {
            let k = self.index(n + 1);
            list.swap(k, n);
        }
    }
}

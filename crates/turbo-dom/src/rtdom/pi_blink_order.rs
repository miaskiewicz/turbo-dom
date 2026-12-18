//! Blink-compatible order for parsed processing-instruction attributes.
//!
//! The hash follows the BSD-2-Clause rapidhash implementation by Nicolas De Carli
//! (2024); see `pi_blink_order.LICENSE`. Blink keeps the low 24 bits, then its
//! hash table visits occupied buckets in index order.
use super::Attributes;

const SECRET: [u64; 3] = [
    0x2d35_8dcc_aa6c_78a5,
    0x8bb8_4b93_962e_acc9,
    0x4b33_a62e_d433_d4a3,
];
const SEED: u64 = 0xbdd8_9aa9_8270_4029;

fn multiply(a: u64, b: u64) -> (u64, u64) {
    let product = u128::from(a) * u128::from(b);
    (product as u64, (product >> 64) as u64)
}
fn mix(a: u64, b: u64) -> u64 {
    let (low, high) = multiply(a, b);
    low ^ high
}
fn read32(data: &[u8], offset: usize) -> u64 {
    u64::from(u32::from_le_bytes(
        data[offset..offset + 4].try_into().unwrap(),
    ))
}
fn read64(data: &[u8], offset: usize) -> u64 {
    u64::from_le_bytes(data[offset..offset + 8].try_into().unwrap())
}
fn hash(data: &[u8]) -> u32 {
    let len = data.len();
    let mut state = SEED ^ mix(SEED ^ SECRET[0], SECRET[1]) ^ len as u64;
    let (a, b) = if len <= 16 {
        small_hash_words(data)
    } else {
        large_hash_words(data, &mut state)
    };
    let (low, high) = multiply(a ^ SECRET[1], b ^ state);
    let result = (mix(low ^ SECRET[0] ^ len as u64, high ^ SECRET[1]) & 0x00ff_ffff) as u32;
    if result == 0 {
        0x0080_0000
    } else {
        result
    }
}
fn small_hash_words(data: &[u8]) -> (u64, u64) {
    let len = data.len();
    if len >= 4 {
        let delta = if len >= 8 { 4 } else { 0 };
        (
            (read32(data, 0) << 32) | read32(data, len - 4),
            (read32(data, delta) << 32) | read32(data, len - 4 - delta),
        )
    } else if len != 0 {
        (
            (u64::from(data[0]) << 56)
                | (u64::from(data[len / 2]) << 32)
                | u64::from(data[len - 1]),
            0,
        )
    } else {
        (0, 0)
    }
}
fn large_hash_words(data: &[u8], state: &mut u64) -> (u64, u64) {
    let len = data.len();
    let mut offset = 0;
    let mut remaining = len;
    if remaining > 48 {
        let mut other = *state;
        let mut third = *state;
        loop {
            *state = mix(
                read64(data, offset) ^ SECRET[0],
                read64(data, offset + 8) ^ *state,
            );
            other = mix(
                read64(data, offset + 16) ^ SECRET[1],
                read64(data, offset + 24) ^ other,
            );
            third = mix(
                read64(data, offset + 32) ^ SECRET[2],
                read64(data, offset + 40) ^ third,
            );
            offset += 48;
            remaining -= 48;
            if remaining < 48 {
                break;
            }
        }
        *state ^= other ^ third;
    }
    if remaining > 16 {
        *state = mix(
            read64(data, offset) ^ SECRET[2],
            read64(data, offset + 8) ^ *state ^ SECRET[1],
        );
        if remaining > 32 {
            *state = mix(
                read64(data, offset + 16) ^ SECRET[2],
                read64(data, offset + 24) ^ *state,
            );
        }
    }
    (read64(data, len - 16), read64(data, len - 8))
}
fn name_hash(name: &[u16]) -> u32 {
    let mut bytes = Vec::new();
    if name.iter().all(|&unit| unit <= 0xff) {
        bytes.extend(name.iter().map(|&unit| unit as u8));
    } else {
        for &unit in name {
            bytes.extend_from_slice(&unit.to_le_bytes());
        }
    }
    hash(&bytes)
}
// Keep adversarial hash collisions from making one read unbounded. If this
// budget is exceeded, retain the original source order instead.
const MAX_BUCKET_PROBES: usize = 1_000_000;
type Slot = (u32, usize);
fn insert(table: &mut [Option<Slot>], entry: Slot, probes: &mut usize, limit: usize) -> bool {
    let mask = table.len() - 1;
    let mut slot = entry.0 as usize & mask;
    let mut step = 1;
    loop {
        if *probes == limit {
            return false;
        }
        *probes += 1;
        if table[slot].is_none() {
            table[slot] = Some(entry);
            return true;
        }
        slot = (slot + step) & mask;
        step += 1;
    }
}
// DOM-DEVIATION:pi-attribute-reparse-order: Chrome enumerates parsed names in hash-bucket order.
pub(super) fn order(attrs: Attributes) -> Attributes {
    order_with_budget(attrs, MAX_BUCKET_PROBES)
}
fn order_with_budget(attrs: Attributes, limit: usize) -> Attributes {
    if attrs.len() < 2 {
        return attrs;
    }
    let mut table = vec![None; 8];
    let mut probes = 0;
    for (index, entry) in attrs.iter().enumerate() {
        let digest = name_hash(&entry.0);
        if !insert(&mut table, (digest, index), &mut probes, limit) {
            return attrs;
        }
        if index + 1 >= table.len() / 2 {
            let mut grown = vec![None; table.len() * 2];
            for entry in table.into_iter().flatten() {
                if !insert(&mut grown, entry, &mut probes, limit) {
                    return attrs;
                }
            }
            table = grown;
        }
    }
    let mut remaining: Vec<_> = attrs.into_iter().map(Some).collect();
    table
        .into_iter()
        .flatten()
        .map(|(_, index)| remaining[index].take().unwrap())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rehash_budget_exhaustion_preserves_all_attributes() {
        let attrs: Attributes = ["a", "b", "c", "d"]
            .into_iter()
            .map(|name| (name.encode_utf16().collect(), vec![42]))
            .collect();
        assert_eq!(order_with_budget(attrs.clone(), 4), attrs);
        assert_ne!(hash(&[]), 0);
    }

    #[test]
    fn exhausted_collision_budget_preserves_source_order() {
        let attrs: Attributes = ["a", "x", "c"]
            .into_iter()
            .map(|name| (name.encode_utf16().collect(), Vec::new()))
            .collect();
        assert_eq!(order_with_budget(attrs.clone(), 1), attrs);
        assert_ne!(order(attrs.clone()), attrs);
    }
}

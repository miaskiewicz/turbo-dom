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
// Every table has power-of-two capacity and is at most half full before
// insertion. Triangular probes permute all slots, so an insertion ends within
// capacity probes. See docs/dom-conformance/pi-order-bounds.md for the proof.
// The total bound is <= 12*n*n probes and O(n + UTF-16 input) memory; there is
// no fixed global budget that can silently change a large input's order.
type Slot = (u32, usize);
fn insert(table: &mut [Option<Slot>], entry: Slot) -> usize {
    let mask = table.len() - 1;
    let mut slot = entry.0 as usize & mask;
    let mut step = 1;
    loop {
        if table[slot].is_none() {
            table[slot] = Some(entry);
            return step;
        }
        slot = (slot + step) & mask;
        step += 1;
    }
}
// DOM-DEVIATION:pi-attribute-reparse-order: Chrome enumerates parsed names in hash-bucket order.
pub(super) fn order(attrs: Attributes) -> Attributes {
    if attrs.len() < 2 {
        return attrs;
    }
    let mut table = vec![None; 8];
    for (index, entry) in attrs.iter().enumerate() {
        insert(&mut table, (name_hash(&entry.0), index));
        if index + 1 >= table.len() / 2 {
            let mut grown = vec![None; table.len() * 2];
            for entry in table.into_iter().flatten() {
                insert(&mut grown, entry);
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
    use sha2::{Digest, Sha256};

    #[test]
    fn large_orders_match_every_name_in_pinned_chrome_controls() {
        let control: serde_json::Value =
            serde_json::from_str(include_str!("pi_order_large_0812_chrome158.json")).unwrap();
        assert_eq!(control["chromeVersion"], "158.0.8127.88");
        assert_eq!(
            control["probe"]["sha256"],
            format!(
                "{:x}",
                Sha256::digest(include_bytes!(
                    "../../../turbo-dom-browser-env/src/pi_order_large_0812_probe.js"
                ))
            )
        );
        for row in control["rows"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|row| row["route"] == "initial")
        {
            let count = usize::try_from(row["count"].as_u64().unwrap()).unwrap();
            let attrs = (0..count)
                .map(|index| (format!("a{index}").encode_utf16().collect(), Vec::new()))
                .collect();
            let ordered = order(attrs);
            assert_eq!(ordered.len(), count);
            let mut digest = Sha256::new();
            for (index, (name, _)) in ordered.iter().enumerate() {
                if index > 0 {
                    digest.update([0]);
                }
                digest.update(String::from_utf16(name).unwrap().as_bytes());
            }
            assert_eq!(
                format!("{:x}", digest.finalize()),
                row["sha256"].as_str().unwrap()
            );
        }
    }
    #[test]
    fn triangular_probes_visit_every_bucket_before_repeating() {
        for power in 3..=12 {
            let capacity = 1usize << power;
            let mut seen = vec![false; capacity];
            let mut slot = 0;
            for step in 1..=capacity {
                assert!(!seen[slot]);
                seen[slot] = true;
                slot = (slot + step) & (capacity - 1);
            }
            assert!(seen.iter().all(|occupied| *occupied));
        }
        assert_ne!(hash(&[]), 0);
    }

    #[test]
    fn colliding_insertions_have_the_documented_capacity_bound() {
        for power in 3..=12 {
            let capacity = 1usize << power;
            let mut table = vec![None; capacity];
            for index in 0..capacity / 2 {
                assert!(insert(&mut table, (0, index)) <= capacity);
            }
            assert_eq!(table.iter().flatten().count(), capacity / 2);
        }
    }
}

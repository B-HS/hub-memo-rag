use base64::{Engine, prelude::BASE64_STANDARD};

/// How long the vectors of the hub are. It refuses any others.
pub const DIMENSIONS: usize = 1024;
/// The largest number of a byte with a sign. Its negative counterpart has one more, which is left out to keep both sides equal.
const SCALE: f32 = 127.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum VectorError {
    #[error("the model answered with {found} numbers, but {needed} are needed")]
    TooShort { found: usize, needed: usize },
    #[error("the model answered with something that has no direction")]
    NoDirection,
}

/// Shortens a vector and stores it in one byte for every dimension, as text.
///
/// Only models that were trained for it may be cut off. Only the direction matters, so the length is made the same for all.
pub fn encode(vector: &[f32], dimensions: usize) -> Result<String, VectorError> {
    let kept = vector.get(..dimensions).ok_or(VectorError::TooShort {
        found: vector.len(),
        needed: dimensions,
    })?;
    let length = kept.iter().map(|number| number * number).sum::<f32>().sqrt();
    if !length.is_normal() {
        return Err(VectorError::NoDirection);
    }
    let bytes: Vec<_> = kept.iter().map(|number| to_byte(number / length)).collect();
    Ok(BASE64_STANDARD.encode(bytes))
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "no number of a vector of length one is larger than one"
)]
fn to_byte(number: f32) -> u8 {
    ((number * SCALE).round() as i8).cast_unsigned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn decode(text: &str) -> Vec<i8> {
        BASE64_STANDARD.decode(text).unwrap().into_iter().map(u8::cast_signed).collect()
    }

    #[test]
    fn keeps_the_direction_only() {
        assert_eq!(decode(&encode(&[3.0, -4.0], 2).unwrap()), [76, -102]);
        assert_eq!(encode(&[3.0, -4.0], 2), encode(&[0.3, -0.4], 2));
        assert_eq!(decode(&encode(&[-1.0, 0.0], 2).unwrap()), [-127, 0]);
    }

    #[test]
    fn cuts_off_what_is_too_long() {
        assert_eq!(encode(&[3.0, -4.0, 100.0], 2), encode(&[3.0, -4.0], 2));
        assert_eq!(encode(&[1.0], 2), Err(VectorError::TooShort { found: 1, needed: 2 }));
    }

    #[test]
    fn refuses_what_has_no_direction() {
        for vector in [[0.0, 0.0], [f32::NAN, 1.0], [f32::INFINITY, 1.0]] {
            assert_eq!(encode(&vector, 2), Err(VectorError::NoDirection));
        }
    }
}

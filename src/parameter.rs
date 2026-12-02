//! Query-string parameter decoding.

use std::borrow::Cow;

use crate::{ParserLimits, RqsError, RqsResult};

/// Bound raw bytes and nonempty parameter count, split on raw `&`, then decode each component
/// once. Encoded ampersands remain value data; malformed escapes or UTF-8 fail the whole query.
pub(crate) fn decode_parameters(query: &str, limits: ParserLimits) -> RqsResult<Vec<Cow<'_, str>>> {
    if query.len() > limits.max_query_bytes {
        return Err(RqsError::QueryTooLarge {
            max_bytes: limits.max_query_bytes,
        });
    }

    let mut parameters = Vec::new();
    for raw in query.split('&').filter(|parameter| !parameter.is_empty()) {
        if parameters.len() >= limits.max_parameters {
            return Err(RqsError::TooManyParameters {
                max_parameters: limits.max_parameters,
            });
        }
        parameters.push(decode_component(raw)?);
    }
    Ok(parameters)
}

/// Decode percent bytes and form-style `+` spaces, rejecting truncated escapes and non-UTF-8
/// output.
fn decode_component(raw: &str) -> RqsResult<Cow<'_, str>> {
    if !raw
        .as_bytes()
        .iter()
        .any(|byte| matches!(byte, b'%' | b'+'))
    {
        return Ok(Cow::Borrowed(raw));
    }
    decode_escaped(raw).map(Cow::Owned)
}

/// Decode a component containing at least one form escape into an owned UTF-8 string.
fn decode_escaped(raw: &str) -> RqsResult<String> {
    let mut output = Vec::with_capacity(raw.len());
    let bytes = raw.as_bytes();
    let mut index = 0;
    while index < bytes.len() {
        match bytes[index] {
            b'+' => {
                output.push(b' ');
                index += 1;
            }
            b'%' => {
                let Some(decoded) = decode_hex_byte(bytes, index) else {
                    return Err(RqsError::InvalidEncoding);
                };
                output.push(decoded);
                index += 3;
            }
            byte => {
                output.push(byte);
                index += 1;
            }
        }
    }
    String::from_utf8(output).map_err(|_| RqsError::InvalidEncoding)
}

/// Read the two hexadecimal digits following a percent sign, returning None for missing or
/// invalid digits.
fn decode_hex_byte(bytes: &[u8], index: usize) -> Option<u8> {
    let high = *bytes.get(index + 1)?;
    let low = *bytes.get(index + 2)?;
    Some(hex_value(high)? * 16 + hex_value(low)?)
}

/// Convert one ASCII hexadecimal digit to its numeric nibble, accepting either letter case.
fn hex_value(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_utf8_component_borrows_input() {
        assert!(matches!(
            decode_component("name=café"),
            Ok(Cow::Borrowed("name=café"))
        ));
    }

    #[test]
    fn escaped_component_owns_decoded_bytes() {
        assert!(
            matches!(decode_component("name=caf%C3%A9+au+lait"), Ok(Cow::Owned(value)) if value == "name=café au lait")
        );
    }

    #[test]
    fn later_invalid_encoding_precedes_unknown_field() {
        assert_eq!(
            crate::parse("unknown=3&name=%FF", &crate::FieldCatalog::new()),
            Err(RqsError::InvalidEncoding)
        );
    }
}

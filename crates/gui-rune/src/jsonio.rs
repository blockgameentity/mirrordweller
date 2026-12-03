//! The small JSON readers the shell needs, kept here so no module reaches for
//! a full parser to answer one question.

/// `JSON.parse` of a string array: the values when the document is an array of
/// strings, otherwise an error. Numbers and other kinds are rejected rather
/// than stringified, which is what the lists expect.
pub fn decode_string_array(text: &str) -> Result<Vec<String>, ()> {
    let text = text.trim();
    let inner = text
        .strip_prefix('[')
        .and_then(|rest| rest.strip_suffix(']'))
        .ok_or(())?;
    let mut values = Vec::new();
    if inner.trim().is_empty() {
        return Ok(values);
    }
    for part in inner.split(',') {
        let part = part.trim();
        let value = part
            .strip_prefix('"')
            .and_then(|rest| rest.strip_suffix('"'))
            .ok_or(())?;
        if value.contains('\\') {
            return Err(());
        }
        values.push(value.to_owned());
    }
    Ok(values)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_array_of_strings_reads_back_in_order() {
        assert_eq!(decode_string_array("[]"), Ok(Vec::new()));
        assert_eq!(decode_string_array(" [ ] "), Ok(Vec::new()));
        assert_eq!(
            decode_string_array(r#"["a","b c"]"#),
            Ok(vec!["a".to_owned(), "b c".to_owned()])
        );
    }

    #[test]
    fn anything_that_is_not_an_array_of_plain_strings_is_an_error() {
        assert!(decode_string_array("").is_err());
        assert!(decode_string_array("{}").is_err());
        assert!(decode_string_array(r#"["a",]"#).is_err());
        assert!(decode_string_array(r#"[1]"#).is_err());
        assert!(decode_string_array(r#"["a\"]"#).is_err());
        assert!(decode_string_array("[a]").is_err());
    }
}


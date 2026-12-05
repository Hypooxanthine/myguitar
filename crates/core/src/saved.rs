//! The version of a saved JSON document, and its migration step by step
//! to the current one (ADR 0009).

use serde_json::Value;
use thiserror::Error;

/// The key that holds the version of a saved document.
pub const VERSION_KEY: &str = "version";

/// One migration: from a document of version `n` to version `n + 1`.
pub type Step<'a> = &'a dyn Fn(Value) -> Value;

/// Why a saved document cannot be brought to the current version. Each
/// message follows the name of the document, as in "its index has…".
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum VersionError {
    #[error("has version {found}, this myguitar reads up to version {current}")]
    Newer { found: u64, current: u64 },
    #[error("has a version that is not a whole number from 1")]
    Invalid,
    #[error("holds no fields")]
    NotAnObject,
}

/// The current version for these `steps`: one past the number of steps,
/// as version 1 needs none.
pub fn current(steps: &[Step]) -> u64 {
    steps.len() as u64 + 1
}

/// Brings `document` to the current version by running the steps from its
/// own version, one by one. A document without a version was written
/// before versions, as version 1. The result carries the current version.
pub fn upgrade(document: Value, steps: &[Step]) -> Result<Value, VersionError> {
    let current = current(steps);
    let found = match document.get(VERSION_KEY) {
        _ if !document.is_object() => return Err(VersionError::NotAnObject),
        None => 1,
        Some(version) => version
            .as_u64()
            .filter(|&version| version >= 1)
            .ok_or(VersionError::Invalid)?,
    };
    if found > current {
        return Err(VersionError::Newer { found, current });
    }
    let mut document = steps[(found - 1) as usize..]
        .iter()
        .fold(document, |document, step| step(document));
    let Some(fields) = document.as_object_mut() else {
        return Err(VersionError::NotAnObject);
    };
    fields.insert(VERSION_KEY.to_owned(), current.into());
    Ok(document)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    /// Appends `mark` to the `trail` of a document.
    fn marking(mark: &'static str) -> impl Fn(Value) -> Value {
        move |mut document| {
            let trail = document["trail"].as_str().unwrap_or_default();
            document["trail"] = format!("{trail}{mark}").into();
            document
        }
    }

    #[test]
    fn the_current_version_follows_the_steps() {
        assert_eq!(current(&[]), 1);
        let step = marking("a");
        assert_eq!(current(&[&step, &step]), 3);
    }

    #[test]
    fn a_current_document_is_left_as_it_is() {
        let document = json!({ "version": 1, "tempo": 92 });
        assert_eq!(upgrade(document.clone(), &[]), Ok(document));
    }

    #[test]
    fn a_document_without_version_is_version_one() {
        let (a, b) = (marking("a"), marking("b"));
        assert_eq!(
            upgrade(json!({ "tempo": 92 }), &[&a, &b]),
            Ok(json!({ "version": 3, "tempo": 92, "trail": "ab" }))
        );
    }

    #[test]
    fn an_older_document_runs_only_the_steps_after_its_version() {
        let (a, b, c) = (marking("a"), marking("b"), marking("c"));
        assert_eq!(
            upgrade(json!({ "version": 2 }), &[&a, &b, &c]),
            Ok(json!({ "version": 4, "trail": "bc" }))
        );
    }

    #[test]
    fn a_newer_document_is_refused() {
        let error = upgrade(json!({ "version": 3 }), &[]).unwrap_err();
        assert_eq!(
            error,
            VersionError::Newer {
                found: 3,
                current: 1
            }
        );
        assert_eq!(
            error.to_string(),
            "has version 3, this myguitar reads up to version 1"
        );
    }

    #[test]
    fn a_version_that_is_not_a_whole_number_from_one_is_refused() {
        for version in [json!(0), json!(-1), json!(1.5), json!("1"), json!(null)] {
            assert_eq!(
                upgrade(json!({ "version": version }), &[]),
                Err(VersionError::Invalid),
                "{version}"
            );
        }
    }

    #[test]
    fn a_document_without_fields_is_refused() {
        for document in [json!(null), json!([1]), json!("text")] {
            assert_eq!(upgrade(document, &[]), Err(VersionError::NotAnObject));
        }
        let ruin = |_| json!(null);
        assert_eq!(upgrade(json!({}), &[&ruin]), Err(VersionError::NotAnObject));
    }
}

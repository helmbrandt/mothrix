// SPDX-License-Identifier: MPL-2.0

//! [`RoomKey`]: how the front ends know a room.

/// How the front ends know a room: its room id, with `profile/` in front
/// for every profile but `default` (`work/!abc:example.org`), since two
/// accounts can be in the same room. Never the same thing as a room id:
/// no SDK call takes one. A key is made from a room id where an account's
/// news reaches the front end ([`RoomKey::of`], by
/// [`crate::accounts::Accounts::deliver`] and the sections' merge), and
/// gives its id back only where a command goes to its account
/// ([`crate::accounts::split`]).
///
/// What carries rooms between a front end and an account's backend is
/// generic over how it names them ([`crate::matrix::Command`],
/// [`crate::matrix::Update`], [`crate::model::RoomEntry`] …): by their
/// keys in the front ends (the default), by their ids (`String`) in the
/// backend.
///
/// Written down (the config's sections, `state.json`, the screens'
/// events) a key is its text alone.
#[derive(
    Clone,
    Debug,
    Default,
    PartialEq,
    Eq,
    Hash,
    PartialOrd,
    Ord,
    serde::Serialize,
    serde::Deserialize,
)]
#[serde(transparent)]
pub struct RoomKey(String);

impl RoomKey {
    /// The key of the room `room_id` of the account whose keys begin with
    /// `prefix` ([`crate::accounts::prefix_for`]).
    pub fn of(prefix: &str, room_id: &str) -> Self {
        Self(format!("{prefix}{room_id}"))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// A key as it was written down: read from a file or a command line,
/// sent by the screens, in a test. Not a room id made a key: that is
/// [`RoomKey::of`].
impl From<&str> for RoomKey {
    fn from(key: &str) -> Self {
        Self(key.to_owned())
    }
}

impl std::fmt::Display for RoomKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::borrow::Borrow<str> for RoomKey {
    fn borrow(&self) -> &str {
        &self.0
    }
}

impl PartialEq<str> for RoomKey {
    fn eq(&self, other: &str) -> bool {
        self.0 == other
    }
}

impl PartialEq<&str> for RoomKey {
    fn eq(&self, other: &&str) -> bool {
        self.0 == *other
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_is_written_down_as_its_text_alone() {
        let key = RoomKey::of("work/", "!abc:x.org");
        assert_eq!(key, "work/!abc:x.org");
        assert_eq!(serde_json::to_string(&key).unwrap(), "\"work/!abc:x.org\"");
        let read: RoomKey = serde_json::from_str("\"!abc:x.org\"").unwrap();
        assert_eq!(read, RoomKey::of("", "!abc:x.org"));
    }
}

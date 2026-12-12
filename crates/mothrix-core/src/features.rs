// SPDX-License-Identifier: MPL-2.0
//
//! What an account's server offers: all of Matrix, or, for an account in
//! IServ mode (`iserv` in the config, by profile), what IServ's messenger
//! has. A school's IServ runs a Synapse, but its own app has no spaces,
//! no threads, no notification setting per room, no encryption, and only
//! the school makes rooms and chats; what mothrix would do there beyond
//! that the others never see. Every front end asks here, by the account
//! (`ClientState::features`) or the room (`ClientState::room_features`),
//! before it offers one of these, and Rust refuses what it does not
//! offer.

use serde::Serialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Features {
    /// Rooms listed under the space they are in (as the preference says).
    pub spaces: bool,
    /// A thread started at a message that has none (one that has a
    /// thread opens it all the same).
    pub new_threads: bool,
    /// A room's own notification setting (all, mentions, mute).
    pub room_notify: bool,
    /// New rooms and direct chats (joining one and accepting an
    /// invitation are always there).
    pub new_chats: bool,
    /// Verifying devices and people, key backup, the recovery key,
    /// resetting the identity, encrypting a room.
    pub encryption: bool,
}

impl Features {
    /// All of Matrix.
    pub const ALL: Features = Features {
        spaces: true,
        new_threads: true,
        room_notify: true,
        new_chats: true,
        encryption: true,
    };

    /// What IServ's messenger has.
    pub const ISERV: Features = Features {
        spaces: false,
        new_threads: false,
        room_notify: false,
        new_chats: false,
        encryption: false,
    };

    /// Those of an account in IServ mode or not.
    pub fn of(iserv: bool) -> Self {
        if iserv { Self::ISERV } else { Self::ALL }
    }
}

/// What is said where something is not offered, by every front end.
pub const NOT_ON_ISERV: &str = "Not in IServ mode: IServ's messenger does not have it.";

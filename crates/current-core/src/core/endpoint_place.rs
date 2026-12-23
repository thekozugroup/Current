//! Where a saved key may go: the place it was saved for, or one that somebody confirmed.

use reqwest::Url;

use crate::{
    error::{ApiError, ErrorReason, FieldError, HeldBack},
    providers::is_loopback,
};

/// Whoever answers at a base URL.
struct Place(Url);

impl Place {
    fn of(base_url: &str) -> Option<Self> {
        let url = Url::parse(base_url).ok().filter(Url::has_host)?;
        Some(Self(url))
    }

    /// Whether others on the way can read what is sent. Nothing leaves this machine for a
    /// server on it.
    fn is_open(&self) -> bool {
        self.0.scheme() != "https" && !is_loopback(&self.0)
    }

    /// The host as people write it, with a port that is not the usual one. An open place has
    /// its scheme, so that nobody confirms it for the encrypted one.
    fn name(&self) -> String {
        let scheme = if self.is_open() { "http://" } else { "" };
        format!("{scheme}{}", self.host())
    }

    fn host(&self) -> String {
        let port = self.0.port().map(|port| format!(":{port}"));
        format!(
            "{}{}",
            self.0.host_str().unwrap_or_default(),
            port.unwrap_or_default()
        )
    }

    /// Whether what was saved for this place may go to `next` without a question: to the same
    /// scheme, host and port, or to the same server once it has encryption.
    fn covers(&self, next: &Self) -> bool {
        let same_port = self.0.port_or_known_default() == next.0.port_or_known_default();
        // With the usual port of each scheme, or with one port for both.
        self.0.host_str() == next.0.host_str()
            && (same_port || self.host() == next.host())
            && (!next.is_open() || self.is_open())
    }
}

/// Refuses to take what was saved for the address `old` to the address `new`, unless
/// `confirmed` names the place it would go to. Servers do move, but nobody should give a key
/// away by accident.
pub(super) fn allow(
    held_back: HeldBack,
    old: &str,
    new: &str,
    confirmed: Option<&str>,
) -> Result<(), ApiError> {
    let (old, new) = (Place::of(old), Place::of(new));
    let name = new.as_ref().map(Place::name).unwrap_or_default();
    let covered = (old.as_ref().zip(new.as_ref())).is_some_and(|(old, new)| old.covers(new));
    if covered || confirmed.is_some_and(|place| place.trim().eq_ignore_ascii_case(&name)) {
        return Ok(());
    }
    let open = new.as_ref().is_some_and(Place::is_open);
    let same_host = (old.as_ref().zip(new.as_ref()))
        .is_some_and(|(old, new)| !old.is_open() && old.0.host_str() == new.0.host_str());
    let message = if open && same_host {
        loses_encryption(held_back, &name)
    } else {
        let old = old.map_or_else(|| "another address".to_owned(), |old| old.host());
        let mut text = moves(held_back, &old, &name);
        if open {
            text.push_str(" Nothing sent there is encrypted.");
        }
        text
    };
    Err(ApiError {
        host: Some(name),
        held_back: Some(held_back),
        ..ApiError::invalid(vec![FieldError {
            field: "baseUrl".to_owned(),
            message,
            reason: Some(ErrorReason::StoredKeyNewHost),
        }])
    })
}

fn moves(held_back: HeldBack, old: &str, new: &str) -> String {
    match held_back {
        HeldBack::Key => format!(
            "The saved key belongs to {old}. Enter the key for {new}, or confirm that the saved one may be sent there."
        ),
        HeldBack::Headers => format!(
            "The saved header values belong to {old}. Enter those for {new}, or confirm that the saved ones may be sent there."
        ),
        HeldBack::Both => format!(
            "The saved key and header values belong to {old}. Enter those for {new}, or confirm that the saved ones may be sent there."
        ),
    }
}

fn loses_encryption(held_back: HeldBack, new: &str) -> String {
    let (what, they) = match held_back {
        HeldBack::Key => ("key", "it"),
        HeldBack::Headers => ("header values", "they"),
        HeldBack::Both => ("key and header values", "they"),
    };
    format!(
        "At {new}, the saved {what} would be sent without encryption. Keep https, or confirm that {they} may be sent this way."
    )
}

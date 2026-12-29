//! The person behind the door's stamp, and the map between a person and the actor record that the guard's kinds reference.
//!
//! Pattern: Adapter - the person is taken from the stamp only; the actor map is injected by the composition root.

use fs_core_contract::Acting;
use fs_core_door_client::Verified;

use crate::GlueFault;

/// The map between a person (the canonical reference text) and the id text of their actor record (the target of `by` and `person`).
pub trait Actors {
    /// The actor record of the person.
    fn actor_of(&self, person: &str) -> Option<String>;
    /// The person of an actor record.
    fn person_of(&self, actor: &str) -> Option<String>;
}

/// The person of a call that is a person's own hand: acting Person, origin Person, no delegation. Nothing else gives a person to a word.
///
/// # Errors
/// [`GlueFault::NotPerson`].
pub fn person_of_stamp(call: &Verified) -> Result<String, GlueFault> {
    let stamp = call.stamp();
    if stamp.delegated().is_some()
        || stamp.acting() != Acting::Person
        || stamp.origin_acting() != Acting::Person
    {
        return Err(GlueFault::NotPerson);
    }
    Ok(stamp.caller().canonical())
}

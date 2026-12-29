//! The glue of the guard module: the one place where a human-only word meets the object host.
//!
//! A word comes with TWO calls: the person's own call (the door's stamp says who acts; it is the only source of the person) and the module's seat
//! call (a machine seat whose principal is that person; the host reads and writes only as the seat). The glue reads the guard's state as one
//! snapshot, checks the device proof of the person, asks the pure plan of the word, and applies the plan, the challenge row and the log row in
//! ONE unit of the host. Nothing here decides anything the plans decide.
//!
//! Pattern: Facade over the host (read snapshot, plan, apply one unit).

#![deny(missing_docs)]
#![warn(clippy::pedantic)]

mod fault;
mod person;
mod read;
mod run;
mod write;

pub use fault::GlueFault;
pub use person::Actors;
pub use run::{Entropy, Guard, OsEntropy, Word};

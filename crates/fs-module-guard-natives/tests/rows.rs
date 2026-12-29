//! Rows of the pure natives: an ended record never counts, an ending happens once, the mode fails closed.
//!
//! Pattern: Table of rows.

use fs_module_guard_natives::{EndFault, Mode, Standing, end, read_mode, standing};

#[test]
fn a_record_without_endedat_counts_and_one_with_it_does_not() {
    assert_eq!(standing(None), Standing::Active);
    assert_eq!(standing(Some(0)), Standing::Ended);
    assert_eq!(standing(Some(1_794_823_200_000)), Standing::Ended);
}

#[test]
fn an_ending_is_made_once_and_a_second_one_is_refused_with_a_closed_word() {
    assert_eq!(end(None, 42), Ok(42));
    let again = end(Some(42), 99);
    assert_eq!(again, Err(EndFault::AlreadyEnded));
    assert_eq!(again.unwrap_err().code(), "guard-already-ended");
}

#[test]
fn the_mode_is_open_only_for_the_exact_word_and_everything_else_is_stopped() {
    assert_eq!(read_mode(Some("open")), Mode::Open);
    for word in [
        None,
        Some("stopped"),
        Some("Open"),
        Some("running"),
        Some(""),
    ] {
        assert_eq!(read_mode(word), Mode::Stopped, "{word:?}");
    }
}

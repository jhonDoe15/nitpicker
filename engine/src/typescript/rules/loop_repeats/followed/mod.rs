//! Loops whose next request follows from the last answer: a cursor kept in an object, the last row of a page, and
//! the test that tells such a value from the item of a pass.
mod cursor_holders;
pub mod last_rows;
pub mod picked_items;

use crate::typescript::rules::loop_repeats::paging::is_paging_call;
use crate::typescript::rules::support::view::Node;

/// The call reads the next page of its loop; `lp` is `None` for an iteration callback.
pub fn reads_next_page(call: Node, lp: Option<Node>) -> bool {
    is_paging_call(call, lp) || cursor_holders::follows_held_cursor(call, lp)
}

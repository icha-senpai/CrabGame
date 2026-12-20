//! The authoritative game module. No player or content tables have been defined yet.

use spacetimedb::{ReducerContext, reducer};

#[reducer(init)]
fn init(_ctx: &ReducerContext) {}

use crate::engine::geometry::entity_store::ShapeId;

pub mod event_manager;
pub mod pub_sub;

pub use splash_common::events::{Event as CommonEvent, EventType, HitTester};

pub type Event = CommonEvent<ShapeId>;

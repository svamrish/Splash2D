use crate::engine::geometry::entity_store::ShapeId;
pub use splash_common::events::pub_sub::{
    EventHandler as CommonEventHandler, PubSub as CommonPubSub,
};

pub type EventHandler = CommonEventHandler<ShapeId>;
pub type Subscriber = EventHandler;
pub type PubSub = CommonPubSub<ShapeId>;

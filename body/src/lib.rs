//! The desktop creature's body. What is shared lives here; a system's own part is in `system/`.

/// What he is called wherever a person reads it. The plugin has its own in `name.ts`; nothing else spells it out.
pub const NAME: &str = "Pixi";

pub mod app;
pub mod aside;
pub mod blocks;
pub mod clay;
pub mod composer;
pub mod figure;
pub mod form;
pub mod grain;
pub mod icons;
pub mod life;
pub mod light;
pub mod look;
pub mod mind;
pub mod paint;
pub mod sound;
pub mod space;
pub mod system;
pub mod things;
pub mod wire;
pub mod world;

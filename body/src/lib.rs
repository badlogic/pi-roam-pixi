//! The desktop creature's body. What is shared lives here; a system's own part is in `system/`.

/// What he is called wherever a person reads it. The plugin has its own in `name.ts`; nothing else spells it out.
pub const NAME: &str = "Pixi";

pub mod app;
pub mod life;
pub mod mesh;
pub mod paint;
pub mod pose;
pub mod system;
pub mod wire;
pub mod world;

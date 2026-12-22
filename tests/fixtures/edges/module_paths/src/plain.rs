#[path = "parts/leaf.rs"]
pub mod near;

pub mod inline {
    #[path = "far_away.rs"]
    pub mod far;
}

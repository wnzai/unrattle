use super::Area;

pub struct Square(pub f64);
pub struct Circle(pub f64);

impl Area for Square {
    fn name(&self) -> &'static str {
        "square"
    }
    fn area(&self) -> f64 {
        self.0 * self.0
    }
}

impl Area for Circle {
    fn name(&self) -> &'static str {
        "circle"
    }
    fn area(&self) -> f64 {
        ::std::f64::consts::PI * self.0 * self.0
    }
}

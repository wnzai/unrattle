struct Loud(&'static str);

impl Loud {
    fn get(&self) -> u8 {
        1
    }
}

impl Drop for Loud {
    fn drop(&mut self) {
        print!("{} ", self.0);
    }
}

fn tail() -> u8 {
    let _variable = Loud("variable");
    Loud("temporary").get()
}

fn main() {
    let value = tail();
    println!("= {value}");
}

fn main() {
    let f = std::fs::read_to_string(std::env::args().nth(1).unwrap()).unwrap();
    let t: usize = std::env::args().nth(2).unwrap().parse().unwrap();
    println!("{}", reev_context::trim_command_output(&f, t));
}

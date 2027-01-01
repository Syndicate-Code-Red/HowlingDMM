use howling_assets::Atlas;
use howling_environment::Environment;
use howling_formats::Source;
fn main() {
    let now = std::time::Instant::now();
    let mut args = std::env::args().skip(1);
    let env = Environment::read(std::path::Path::new(&args.next().unwrap())).unwrap();
    println!(
        "{} files {} types {} missing {:?}",
        env.files.len(),
        env.types.len(),
        env.missing.len(),
        now.elapsed()
    );
    for path in args {
        let map = Source::read(std::fs::read(&path).unwrap()).unwrap().map;
        let a = Atlas::build(&env, &map);
        println!(
            "{} {} sprites {} fallback {} rows {:?}",
            path,
            a.sprites.len(),
            a.errors.len(),
            a.height(),
            now.elapsed()
        );
        for (k, v) in a.errors.iter().take(6) {
            println!("{} {v}", k.path)
        }
    }
}

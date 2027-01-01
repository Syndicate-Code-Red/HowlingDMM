use howling_formats::Source;
fn main() {
    for path in std::env::args_os().skip(1) {
        let bytes = std::fs::read(&path).unwrap();
        let start = std::time::Instant::now();
        match Source::read(bytes.clone()) {
            Ok(src) => {
                println!(
                    "{path:?}: {:?} {} stacks {:?}",
                    src.map.size(),
                    src.map.stacks().count(),
                    start.elapsed()
                );
                assert_eq!(src.encode(&src.map).unwrap(), bytes)
            }
            Err(e) => panic!("{path:?} {e}"),
        }
    }
}

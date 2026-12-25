mod methods;
mod quiet;
mod reported;
mod review;
mod whole_list;

use crate::rust::rules::per_item::io::IoInLoop;
use crate::rust::rules::per_item::tests::run;

const LIBRARIES: &str = "sqlx = \"0.8\"\ndiesel = \"2\"\ntokio-postgres = \"0.7\"\n";

fn io_with(name: &str, dependencies: &str, library: &str) -> Vec<usize> {
    let sources = [("src/lib.rs", "mod a;\n"), ("src/a.rs", library)];
    run(&IoInLoop::default(), name, dependencies, &sources)
        .into_iter()
        .map(|(_, line)| line)
        .collect()
}

fn io(name: &str, library: &str) -> Vec<usize> {
    io_with(name, LIBRARIES, library)
}

use crate::engine::Options;
use crate::engine::source::SourceFile;
use crate::java::types::project::build;

const FLUENT: &str = "import lombok.Data;
import lombok.experimental.Accessors;
@Data
@Accessors(fluent = true)
class Point { boolean x; boolean aé; int size; }
";

#[test]
fn fluent_accessors_of_a_short_boolean_field_have_its_name() {
    let tree = crate::engine::runner::parse_text(FLUENT, &crate::java::Java).expect("parses");
    let file = SourceFile {
        path: "Point.java".to_string(),
        text: FLUENT.to_string(),
        tree,
        names: Default::default(),
        lone_returns: Vec::new(),
        above: Default::default(),
        patterns: Default::default(),
    };
    let mut options = Options::default();
    let mut none = crate::cli::Args::new("test", &[]);
    assert!(crate::java::settings::argument(&mut none, "--lombok", &mut options));
    let project = build(std::slice::from_ref(&file), &options);
    let point = project.index.get("Point").expect("the class");
    let count = |name: &str| point.methods.iter().filter(|method| method.name == name).count();
    assert_eq!([count("x"), count("aé"), count("size")], [2, 2, 2]);
}

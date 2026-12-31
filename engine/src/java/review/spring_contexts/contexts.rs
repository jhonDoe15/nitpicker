//! The contexts that the test classes of a module start, by configuration and then by mock beans.
use super::classes::TestClass;
use crate::engine::collation::locale_compare;
use regex::Regex;
use rustc_hash::{FxHashMap, FxHashSet};
use std::sync::LazyLock;

const MIN_CONTEXTS: usize = 3;

static BOOT_TEST: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^@SpringBootTest(?-u:\b)").expect("pattern"));
/// An annotation that names the configuration classes, so that none are searched for in the package.
static EXPLICIT_CLASSES: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^@(?:SpringBootTest\(.*(?-u:\b)classes=|ContextConfiguration(?-u:\b))").expect("pattern")
});
/// Annotations that do not change the context.
static OUTSIDE_CONTEXT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        "^@(?:Slf4j|Log4j2|CommonsLog|DisplayName|DisplayNameGeneration|Tags?|TestMethodOrder|TestClassOrder",
        "|TestInstance|FixMethodOrder|Order|Timeout|Execution|SuppressWarnings|Deprecated|Transactional|Rollback",
        r"|Commit|Sql|SqlGroup|SqlConfig)(?-u:\b)",
        r"|^@RunWith\(Spring(?:JUnit4Class)?Runner\.class\)$",
        r"|^@ExtendWith\(\{?(?:SpringExtension|MockitoExtension)\.class\}?\)$",
    ))
    .expect("pattern")
});
static NOT_SHARED: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^@(?:DirtiesContext|Disabled|Ignore)(?-u:\b)").expect("pattern"));

type Chain<'c, 'a> = Vec<&'c TestClass<'a>>;

struct Context<'c, 'a> {
    mocks: String,
    classes: Chain<'c, 'a>,
}

/// A context beside the one that most classes with the same configuration share.
pub struct Extra<'c, 'a> {
    pub reported: &'c TestClass<'a>,
    /// The other classes that start it.
    pub alike: usize,
    pub example: &'c TestClass<'a>,
    /// All contexts of the configuration.
    pub contexts: usize,
    /// The other classes with the configuration.
    pub sharing: usize,
    pub mocks: String,
}

/// The test classes by name; `None` for a name that several have.
type ByName<'c, 'a> = FxHashMap<&'a str, Option<&'c TestClass<'a>>>;

/// A class with its superclasses, if all of them are known and it shares a context with other classes.
fn usable_chain<'c, 'a>(first: &'c TestClass<'a>, by_name: &ByName<'c, 'a>) -> Option<Chain<'c, 'a>> {
    by_name.get(first.name).copied().flatten()?;
    let mut chain = vec![first];
    let mut last = first;
    while let Some(parent) = last.parent {
        last = by_name.get(parent).copied().flatten()?;
        if chain.iter().any(|link| link.name == last.name) {
            return None;
        }
        chain.push(last);
    }
    let annotated = |pattern: &Regex| annotations_of(&chain).any(|text| pattern.is_match(text));
    (annotated(&BOOT_TEST) && !annotated(&NOT_SHARED)).then_some(chain)
}

fn annotations_of<'c>(chain: &'c [&TestClass]) -> impl Iterator<Item = &'c String> {
    chain.iter().flat_map(|link| &link.annotations)
}

fn configuration_of(chain: &[&TestClass], by_package: bool) -> String {
    let mut parts: Vec<String> = annotations_of(chain)
        .filter(|text| !OUTSIDE_CONTEXT.is_match(text))
        .cloned()
        .collect();
    let own = chain.iter().filter(|link| link.has_own_context);
    parts.extend(own.map(|link| format!("own:{}", link.name)));
    if by_package && !annotations_of(chain).any(|text| EXPLICIT_CLASSES.is_match(text)) {
        parts.push(format!("package:{}", chain[0].package));
    }
    parts.sort_unstable();
    parts.dedup();
    parts.join("\n")
}

fn mocks_of(chain: &[&TestClass]) -> String {
    let mut mocks: Vec<&str> = chain.iter().flat_map(|link| &link.mocks).map(String::as_str).collect();
    mocks.sort_unstable();
    mocks.dedup();
    mocks.join(", ")
}

/// The contexts of each configuration, both in the order their first class is listed.
fn contexts_of<'c, 'a>(classes: &'c [TestClass<'a>], by_package: bool) -> Vec<Vec<Context<'c, 'a>>> {
    let mut by_name: ByName = FxHashMap::default();
    let mut met: FxHashSet<&str> = FxHashSet::default();
    for class in classes {
        let known = if met.insert(class.name) { Some(class) } else { None };
        by_name.insert(class.name, known);
    }
    let mut places: FxHashMap<String, usize> = FxHashMap::default();
    let mut configurations: Vec<Vec<Context>> = Vec::new();
    for class in classes.iter().filter(|class| !class.is_abstract && class.has_tests) {
        let Some(chain) = usable_chain(class, &by_name) else {
            continue;
        };
        let place = *places.entry(configuration_of(&chain, by_package)).or_insert_with(|| {
            configurations.push(Vec::new());
            configurations.len() - 1
        });
        let contexts = &mut configurations[place];
        let mocks = mocks_of(&chain);
        if let Some(context) = contexts.iter_mut().find(|context| context.mocks == mocks) {
            context.classes.push(class);
        } else {
            contexts.push(Context {
                mocks,
                classes: vec![class],
            });
        }
    }
    configurations
}

/// The contexts of each configuration that starts several, without the largest. With `by_package`, tests that name no
/// configuration classes find those of their package.
pub fn extra_contexts<'c, 'a>(classes: &'c [TestClass<'a>], by_package: bool) -> Vec<Extra<'c, 'a>> {
    let mut found = Vec::new();
    for mut contexts in contexts_of(classes, by_package) {
        if contexts.len() < MIN_CONTEXTS {
            continue;
        }
        let count = contexts.len();
        let sharing = contexts.iter().map(|context| context.classes.len()).sum::<usize>() - 1;
        contexts.sort_by(|left, right| {
            let by_size = right.classes.len().cmp(&left.classes.len());
            by_size.then_with(|| locale_compare(&left.mocks, &right.mocks))
        });
        let mut others = contexts.into_iter();
        let example = others.next().map(|largest| largest.classes[0]);
        let mut others: Vec<Context> = others.collect();
        others.sort_by(|left, right| locale_compare(left.classes[0].file, right.classes[0].file));
        for (example, extra) in example.into_iter().cycle().zip(others) {
            found.push(Extra {
                reported: extra.classes[0],
                alike: extra.classes.len() - 1,
                example,
                contexts: count,
                sharing,
                mocks: extra.mocks,
            });
        }
    }
    found
}

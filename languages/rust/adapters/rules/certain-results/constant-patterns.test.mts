import { describe, expect, it } from 'vitest';
import { engine } from '../test-support/engine-report.mts';
import { isMarked, MANIFEST, markedLines } from './test-support/marked-lines.mts';

const COMPILE = [
  String.raw`static TAG: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\{@(code|link)").unwrap());`,
  String.raw`static TAG: LazyLock<Regex> = LazyLock::new(|| regex::Regex::new("a\\d\x41\u{1F600}\n").expect("tag"));`,
  'fn made() -> Regex {\n    Regex::new(\n        r#"a"b"#,\n    )\n    .expect("quoted")\n}',
  'fn made() -> Regex { Regex::new(WORD).unwrap() }',
  'fn made() -> Regex { Regex::new(WORD).ok().unwrap() }',
  'fn made() -> Regex { Regex::new(&LISTED).unwrap() }',
  'fn made() -> Regex { Regex::new(concat!(r"\\d", "+")).unwrap() }',
  String.raw`fn made() -> Regex { Regex::new(&format!(r"^{WORD}\.{{2}}{}{next}$", WORD, next = LISTED)).unwrap() }`,
  'fn made() -> Regex { Regex::new(&format!("a\\\\d{WORD}")).unwrap() }',
  'fn made() -> Regex {\n    let text = format!("{WORD}+");\n    Regex::new(&text).unwrap()\n}',
  'fn made() -> Regex { Regex::new("a\\\n        b").unwrap() }',
  'fn made() -> Regex { RegexBuilder::new("a b").case_insensitive(true).ignore_whitespace(true).build().unwrap() }',
  'fn made() -> RegexSet { RegexSet::new(["a", WORD]).unwrap() }',
  'fn made() -> RegexSet { RegexSet::new(&["a", "b"]).unwrap() }',
  'fn made() -> RegexSet { RegexSetBuilder::new(vec!["a", "b"]).multi_line(true).build().unwrap() }',
  String.raw`fn made() -> bytes::Regex { bytes::Regex::new(r"(?-u)\xFF").unwrap() }`,
  'fn made() -> Fancy { Fancy::new("(?<!a)b").unwrap() }',
  'lazy_static! {\n    static ref TAG: Regex = Regex::new("a+").unwrap();\n}',
  'lazy_static::lazy_static! {\n    pub static ref TAG: Regex = Regex::new("a+").unwrap();\n    static ref N: u32 = 1;\n}',
  'thread_local! {\n    static TAG: Regex = Regex::new("a+").unwrap();\n}',
];

const REPORTED = [
  'fn made(name: &str) -> Regex { Regex::new(name).unwrap() }',
  'fn made(name: &str) -> Regex { Regex::new(&format!("^{name}$")).unwrap() }',
  'fn made(name: &str) -> Regex { Regex::new(&format!("^{}$", name)).unwrap() }',
  'fn made(name: &str) -> Regex { Regex::new(&format!("^{}$", regex::escape(name))).unwrap() }',
  'fn made(n: usize) -> Regex { Regex::new(&format!("a{{{n}}}")).unwrap() }',
  'fn made() -> Regex { Regex::new("(a").unwrap() }',
  'fn made() -> Regex { Regex::new(OPEN).unwrap() }',
  'fn made() -> Regex { Regex::new(&format!("{OPEN}a")).unwrap() }',
  'fn made() -> Regex { Regex::new("(?<!a)b").unwrap() }',
  String.raw`fn made() -> Regex { Regex::new(r"(?-u)\xFF").unwrap() }`,
  'fn made() -> Regex { Regex::new(&format!("{WORD:>9}")).unwrap() }',
  'fn made() -> Regex {\n    let mut text = String::from("a");\n    text.push(\'(\');\n    Regex::new(&text).unwrap()\n}',
  'fn made(WORD: &str) -> Regex { Regex::new(WORD).unwrap() }',
  'fn made(given: Option<&str>) -> Regex {\n    let Some(text) = given else { panic!() };\n    Regex::new(text).unwrap()\n}',
  'fn made() -> Vec<Regex> { ["a", "("].iter().map(|text| Regex::new(text).unwrap()).collect() }',
  'fn made() -> Regex { Regex::new(&WORD.replace("w", "(")).unwrap() }',
  'fn made() -> Regex { Regex::new(env!("PATTERN")).unwrap() }',
  'fn made() -> Regex { Regex::new(shop::MISSING).unwrap() }',
  'fn made() -> Regex { RegexBuilder::new("a").size_limit(1).build().unwrap() }',
  'fn made(on: bool) -> Regex { RegexBuilder::new("a").octal(on).build().unwrap() }',
  String.raw`fn made() -> Regex { RegexBuilder::new(r"\xFF\p{L}").unicode(false).build().unwrap() }`,
  'fn made() -> RegexSet { RegexSet::new(["a", "("]).unwrap() }',
  'fn made(listed: &[&str]) -> RegexSet { RegexSet::new(listed).unwrap() }',
  'fn found(text: &str) -> &str { Regex::new("a").unwrap().find(text).unwrap().as_str() }',
  'mod own {\n    pub struct Regex;\n    impl Regex {\n        pub fn new(_: &str) -> Result<Regex, ()> { Err(()) }\n    }\n    fn made() -> Regex { Regex::new("a").unwrap() }\n}',
  'static mut TEXT: &str = "a";\nfn made() -> Regex { Regex::new(unsafe { TEXT }).unwrap() }\nfn again() -> Regex { Regex::new(TEXT).unwrap() }',
  '#[cfg(unix)]\nconst SEP: &str = "/";\n#[cfg(windows)]\nconst SEP: &str = "\\\\";\nfn made() -> Regex { Regex::new(SEP).unwrap() }',
];

describe.skipIf(engine === undefined)('a regular expression that is unwrapped', () => {
  it.each(COMPILE)('has no failure to answer when its text is known and compiles: %s', (code) => {
    expect(isMarked(code)).toBe(true);
  });

  it.each(REPORTED)('stays reported when it may not compile: %s', (code) => {
    expect(isMarked(code)).toBe(false);
  });

  it('is read with the constants of other files', () => {
    const files = {
      'src/lib.rs': 'mod words;\nmod reader;\n',
      'src/words.rs':
        'pub const NAME: &str = r"\\w+";\npub const PAIR: &str = NAME;\npub const OPEN: &str = "(";\n',
      'src/reader.rs':
        'use crate::words::{self, NAME, OPEN};\nuse regex::Regex;\n\npub fn all() {\n' +
        '    Regex::new(&format!("{NAME}=")).unwrap();\n' +
        '    Regex::new(words::PAIR).unwrap();\n' +
        '    Regex::new(OPEN).unwrap();\n}\n',
    };

    expect(markedLines(files)).toEqual([
      'Regex::new(&format!("{NAME}=")).unwrap();',
      'Regex::new(words::PAIR).unwrap();',
    ]);
  });

  it.each([
    [String.raw`\w`, 'std', false],
    [String.raw`\w`, 'unicode', true],
    [String.raw`\w`, 'unicode-perl', true],
    [String.raw`\p{Lu}`, 'unicode-perl', false],
    ['(?i)a', 'unicode-perl', false],
    ['(?i)a', 'unicode-case', true],
    ['(?:a)/+', 'std', true],
    [String.raw`\\w/+`, 'std', true],
  ])('needs the Unicode tables the package has, as %s with %s', (pattern, feature, marked) => {
    const code = `fn made() -> Regex { Regex::new(r"${pattern}").unwrap() }`;
    const some = `regex = { version = "1", default-features = false, features = ["${feature}"] }`;

    expect(isMarked(code, MANIFEST.replace('regex = "1"', some))).toBe(marked);
  });

  it('is not known of another package with the name of the crate', () => {
    const own = MANIFEST.replace('regex = "1"', 'regex = { path = "../regex" }');

    expect(isMarked('fn made() -> Regex { Regex::new("a").unwrap() }', own)).toBe(false);
  });

  it('ends when each name holds the one before it twice', () => {
    const lets = Array.from(
      { length: 60 },
      (_, at) => `    let t${String(at + 1)} = format!("{t${String(at)}}{t${String(at)}}");\n`,
    );
    const code = `fn made() -> Regex {\n    let t0 = "a";\n${lets.join('')}    Regex::new(&t60).unwrap()\n}`;

    expect(isMarked(code)).toBe(false);
  });
});

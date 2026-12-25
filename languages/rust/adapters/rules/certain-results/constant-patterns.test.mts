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
  'fn made() -> Regex {\n    const OPEN: &str = "a";\n    Regex::new(OPEN).unwrap()\n}',
  'fn made() -> Regex {\n    static PAIR: &str = concat!("a", "b");\n    Regex::new(&format!("{0}{0}{1}", PAIR, "c")).unwrap()\n}',
  'fn made() -> Regex { Regex::new(&String::from("a")).unwrap() }',
  'fn made() -> Regex { Regex::new(&WORD.to_string()).unwrap() }',
  'fn made() -> Regex { RegexBuilder::new("a").dot_matches_new_line(true).crlf(true).swap_greed(true).octal(false).unicode(true).build().unwrap() }',
  'fn made() -> bytes::RegexSet { bytes::RegexSet::new(["a"]).unwrap() }',
  String.raw`fn made() -> Regex { Regex::new("\t\r\n\'\"\0").unwrap() }`.replaceAll('\\\\', '\\'),
  'mod inner {\n    pub const TEXT: &str = "a";\n}\nfn made() -> Regex { Regex::new(inner::TEXT).unwrap() }',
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
  'fn made() -> Regex {\n    const WORD: &str = "(";\n    Regex::new(WORD).unwrap()\n}',
  'fn made() -> Regex {\n    static WORD: &str = "(";\n    { Regex::new(&format!("{WORD}")).unwrap() }\n}',
  'fn made() {\n    lazy_static! {\n        static ref WORD: String = "(".to_string();\n        static ref MADE: Regex = Regex::new(&WORD).unwrap();\n    }\n}',
  'mod inner { pub const TEXT: &str = "a"; }\nfn made() -> Regex {\n    mod inner { pub const TEXT: &str = "("; }\n    Regex::new(inner::TEXT).unwrap()\n}',
  'fn made() -> Regex {\n    #[cfg(unix)]\n    let text = "(";\n    #[cfg(not(unix))]\n    let text = "a";\n    Regex::new(text).unwrap()\n}',
  'mod kept { pub const TEXT: &str = "a"; pub const BAD: &str = "("; }\n#[cfg(unix)]\nuse kept::BAD as USED;\n#[cfg(not(unix))]\nuse kept::TEXT as USED;\nfn made() -> Regex { Regex::new(USED).unwrap() }',
  '#[cfg(unix)]\nmod kept { pub const TEXT: &str = "a"; }\n#[cfg(not(unix))]\nmod kept { include!("kept.rs"); }\nfn made() -> Regex { Regex::new(kept::TEXT).unwrap() }',
  'macro_rules! format { ($($all:tt)*) => { String::from("(") }; }\nfn made() -> Regex { Regex::new(&format!("a")).unwrap() }',
  'fn made() -> Regex { Regex::new(concat!("a", 1)).unwrap() }',
  'fn made() -> Regex { Regex::new(&format!("}a")).unwrap() }',
  String.raw`fn made() -> Regex { Regex::new("\q").unwrap() }`,
  'struct Own;\nimpl Own { const TEXT: &str = "("; }\nfn made() -> Regex { Regex::new(Own::TEXT).unwrap() }',
  'fn made() -> RegexSet { RegexSet::new(["a"; 3]).unwrap() }',
  'fn found(text: &str) -> u8 { Regex::new("a").unwrap().captures(text).ok_or(1).unwrap_err() }',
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

  it('is read with the constants of its own program, not with those of the library', () => {
    const files = {
      'src/lib.rs': 'pub const P: &str = "a";\npub const Q: &str = "(";\n',
      'src/main.rs':
        'use regex::Regex;\nconst P: &str = "(";\nconst Q: &str = "a";\n\nfn main() {\n' +
        '    Regex::new(P).unwrap();\n    Regex::new(crate::P).unwrap();\n' +
        '    Regex::new(shop::P).unwrap();\n    Regex::new(Q).unwrap();\n}\n',
    };

    expect(markedLines(files)).toEqual([
      'Regex::new(shop::P).unwrap();',
      'Regex::new(Q).unwrap();',
    ]);
  });

  it.each([
    ['1.5.0', '(?<list>a)', false],
    ['1.5.0', String.raw`\b{start}a`, false],
    ['1.5.0', '(?R)a$', false],
    ['1.5.0', String.raw`(?P<list>\d+)\.a|(?i:b)\b`, true],
    ['1.10', '(?<list>a)', true],
  ])('may be newer than the version the package has: %s with %s', (version, pattern, marked) => {
    const code = `fn made() -> Regex { Regex::new(r"${pattern}").unwrap() }`;

    expect(isMarked(code, MANIFEST.replace('regex = "1"', `regex = "${version}"`))).toBe(marked);
  });

  it('is not known in a package with two versions of the crate', () => {
    const two = `${MANIFEST}old = { package = "regex", version = "0.2" }\n`;

    expect(isMarked('fn made() -> Regex { Regex::new("a").unwrap() }', two)).toBe(false);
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

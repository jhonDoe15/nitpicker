import { globSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { parse } from 'yaml';
import { fieldAt } from '../../json/fields.mts';
import { matchesPaths } from '../affected-jobs.mts';

const root = path.resolve(import.meta.dirname, '../../..');
const action: unknown = parse(
  readFileSync(path.join(root, '.github/actions/engine/action.yml'), 'utf8'),
);

function hashedPatterns(key: string): string[] {
  const expression = String(fieldAt(action, 'runs', 'steps', 0, 'env', key));
  return [...expression.matchAll(/'([^']+)'/g)].map(([, pattern = '']) => pattern);
}

function embeddedFiles(): string[] {
  return globSync('engine/src/**/*.rs', { cwd: root }).flatMap((source) => {
    const text = readFileSync(path.join(root, source), 'utf8');
    return [...text.matchAll(/\binclude(?:_str|_bytes)?!\(\s*"([^"]+)"/g)].map(([, name = '']) =>
      path.posix.join(path.posix.dirname(source.replaceAll(path.sep, '/')), name),
    );
  });
}

const RUST_TEXT =
  /\/\/[^\n]*|\/\*[\s\S]*?\*\/|\br(#*)"[\s\S]*?"\1|"(?:[^"\\]|\\[\s\S])*"|'(?:[^'\\\n]|\\[^\n][^'\n]*)'/g;

function embedsByComputedPath(source: string): boolean {
  return /\binclude(?:_str|_bytes|_dir)?!\(\s*[^"\s]/.test(source.replaceAll(RUST_TEXT, '""'));
}

const EMBEDDED_BY_TESTS = [
  'languages/java/gradle/errorprone/checks.json',
  'languages/java/gradle/errorprone/engine-checks.json',
  'languages/java/gradle/pmd-main-ruleset.xml',
  'shared/library-behaviours/fixtures/range-cases.json',
];

function copiedIntoEngineImage(): string[] {
  const dockerfile = readFileSync(path.join(root, 'Dockerfile'), 'utf8');
  const stage = dockerfile.split(/^FROM /mu).find((text) => /^\S+ AS engine$/mu.test(text)) ?? '';
  return [...stage.matchAll(/^COPY (\S+\/) \/src\/\1$/gmu)].map(([, folder = '']) => folder);
}

describe('the key the engine binary is stored under', () => {
  it('covers every file the engine embeds', () => {
    const embedded = embeddedFiles();
    const patterns = hashedPatterns('SOURCES');

    expect(embedded.includes('languages/java/gradle/errorprone/checks.json')).toBe(true);
    expect(embedded.filter((file) => !matchesPaths(file, patterns))).toEqual([]);
  });

  it('covers the sources, the crates, the toolchain and the build steps themselves', () => {
    const patterns = hashedPatterns('SOURCES');
    const built = [
      'engine/src/main.rs',
      'engine/Cargo.toml',
      'engine/Cargo.lock',
      'engine/rust-toolchain.toml',
      '.github/actions/engine/action.yml',
    ];

    expect(built.filter((file) => !matchesPaths(file, patterns))).toEqual([]);
  });

  it('embeds files only by a literal path, so the check above sees them all', () => {
    const unread = globSync('engine/src/**/*.rs', { cwd: root }).filter((source) =>
      embedsByComputedPath(readFileSync(path.join(root, source), 'utf8')),
    );

    expect(unread).toEqual([]);
  });

  it.each([
    ['include_str!(concat!("a", ".json"))', true],
    [`let quote = '"'; include_bytes!(NAME); let other = "";`, true],
    ["fn f<'a>(text: &'a str) { include!(PATH) }", true],
    ['include_str!("a.json")', false],
    [String.raw`"wrap! { include!(r\"shared.rs\"); }"`, false],
    ['r#"include!(NAME) "quoted""#', false],
    ['// include!(NAME)', false],
  ])('takes %s for a computed path: %s', (source, computed) => {
    expect(embedsByComputedPath(source)).toBe(computed);
  });
});

describe('the image the engine is built in', () => {
  it('holds every file the engine embeds outside its own tests', () => {
    const copied = copiedIntoEngineImage();
    const embedded = embeddedFiles().filter((file) => !EMBEDDED_BY_TESTS.includes(file));

    expect(copied).toEqual(['engine/', 'shared/library-behaviours/']);
    expect(embedded.filter((file) => !copied.some((folder) => file.startsWith(folder)))).toEqual(
      [],
    );
  });
});

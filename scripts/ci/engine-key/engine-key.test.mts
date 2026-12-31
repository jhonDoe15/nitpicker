import { globSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { parse } from 'yaml';
import { fieldAt } from '../../json/fields.mts';
import { engineInputPatterns } from './inputs.mts';
import { matchesPaths } from '../affected-jobs.mts';
import { listOf } from '../../../shared/values/readers.mts';

const root = path.resolve(import.meta.dirname, '../../..');

function yamlAt(file: string): unknown {
  return parse(readFileSync(path.join(root, file), 'utf8'));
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
  'languages/python/rules/environment/roots.py',
  'languages/python/rules/honesty/round_trips/pairs.py',
  'languages/typescript/preset/layout/test-support/layout-cases.json',
  'shared/exceptions/engine/exception-cases.json',
  'shared/library-behaviours/fixtures/range-cases.json',
  'shared/limits/fixtures/limit-cases.json',
  'shared/paths/glob-cases.json',
  'shared/report-output/engine/row-cases.json',
  'shared/rules/design/fixtures/design-cases.json',
  'shared/rules/facts/fixtures/reuse-cases.json',
];

function copiedIntoEngineImage(): string[] {
  const dockerfile = readFileSync(path.join(root, 'Dockerfile'), 'utf8');
  const stage = dockerfile.split(/^FROM /mu).find((text) => /^\S+ AS engine$/mu.test(text)) ?? '';
  return [...stage.matchAll(/^COPY (\S+\/) \/src\/\1$/gmu)].map(([, folder = '']) => folder);
}

describe('the key the engine binary is stored under', () => {
  it('covers every file the engine embeds', () => {
    const embedded = embeddedFiles();
    const patterns = engineInputPatterns(root);

    expect(embedded.includes('languages/java/gradle/errorprone/checks.json')).toBe(true);
    expect(embedded.filter((file) => !matchesPaths(file, patterns))).toEqual([]);
  });

  it('covers the sources, the crates, the toolchain and the build steps themselves', () => {
    const patterns = engineInputPatterns(root);
    const built = [
      'engine/src/main.rs',
      'engine/stubs/mimalloc-safe/Cargo.toml',
      'engine/Cargo.toml',
      'engine/build.rs',
      'engine/vendor/tree-sitter-java/src/parser.c',
      'engine/Cargo.lock',
      'engine/rust-toolchain.toml',
      '.github/actions/engine/action.yml',
      '.github/actions/engine/key/action.yml',
    ];

    expect(built.filter((file) => !matchesPaths(file, patterns))).toEqual([]);
  });

  it("is built anew with a release's optimizations when any of those files changes", () => {
    const workflow = yamlAt('.github/workflows/optimized-engine.yml');
    const paths = new Set(listOf(fieldAt(workflow, 'on', 'push', 'paths')));
    const needed = [...engineInputPatterns(root), '.github/actions/optimized-engine/**'];

    expect(needed.filter((pattern) => !paths.has(pattern))).toEqual([]);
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
  it("is where every file of the engine's build id lies", () => {
    const script = readFileSync(path.join(root, 'engine/build.rs'), 'utf8');
    const list = /EMBEDDED_FOLDERS[^=]*= \[([^\]]*)\]/u.exec(script)?.[1] ?? '';
    const hashed = [...list.matchAll(/"([^"]+)"/g)].map(([, folder = '']) => folder);

    expect(hashed).toEqual(copiedIntoEngineImage());
  });

  it('holds every file the engine embeds outside its own tests', () => {
    const copied = copiedIntoEngineImage();
    const embedded = embeddedFiles().filter((file) => !EMBEDDED_BY_TESTS.includes(file));

    expect(copied).toEqual([
      'engine/',
      'shared/library-behaviours/',
      'shared/exceptions/engine/',
      'shared/limits/',
      'shared/unused-api/',
    ]);
    expect(embedded.filter((file) => !copied.some((folder) => file.startsWith(folder)))).toEqual(
      [],
    );
  });
});

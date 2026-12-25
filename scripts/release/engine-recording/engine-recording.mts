import { spawnSync } from 'node:child_process';
import { mkdirSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { gitLines } from '../../ci/git-listing.mts';

type Source = {
  readonly folder: string;
  readonly files: readonly string[];
  readonly every: number;
};

type Call = readonly [command: string, ...rest: string[]];

const GIT_TIMEOUT_MS = 60_000;
const CALL_TIMEOUT_MS = 900_000;
const FIXTURE = /(?:^|\/)fixtures\//u;
const JAVA_FIXTURES = 'engine/tests/fixtures';
const RUST_SOURCES = 'engine/src';
const XPATH_RULES = 'engine/tests/rules/all.json';
const JAVA_FAMILIES = [
  ['--rules', '_ErrorProne'],
  ['--rules', '_XPath', '--xpath-rules', XPATH_RULES],
  ['--rules', '_SpotBugs'],
  ['--rules', '_JavacLint'],
  ['--rules', 'Checkstyle'],
  [],
];

function tracked(root: string, ...patterns: readonly string[]): string[] {
  const listing = ['-c', 'core.quotePath=false', 'ls-files', '--', ...patterns];
  return gitLines(listing, { cwd: root, timeoutMs: GIT_TIMEOUT_MS });
}

function sources(root: string): Record<'java' | 'typescript' | 'rust', Source> {
  const typescript = tracked(root, '*.ts', '*.tsx', '*.mts').filter((file) => !FIXTURE.test(file));
  return {
    java: { folder: JAVA_FIXTURES, files: tracked(root, `${JAVA_FIXTURES}/*.java`), every: 3 },
    typescript: { folder: '.', files: typescript, every: 8 },
    rust: { folder: RUST_SOURCES, files: tracked(root, `${RUST_SOURCES}/*.rs`), every: 2 },
  };
}

function writtenLists(language: string, source: Source, lists: string) {
  const files = source.files.filter((_, at) => at % source.every === 0);
  if (files.length === 0) {
    throw new Error(`no ${language} files to record the engine on`);
  }
  const fromRoot = path.join(lists, `${language}-from-root.txt`);
  const fromFolder = path.join(lists, `${language}-from-folder.txt`);
  writeFileSync(fromRoot, `${files.join('\n')}\n`);
  const inFolder = files.map((file) => path.posix.relative(source.folder, file));
  writeFileSync(fromFolder, `${inFolder.join('\n')}\n`);
  const facts = ['--language', language, '--project', source.folder, '--files', fromFolder];
  return { files: ['--files', fromRoot], facts };
}

export function recordingCalls(root: string, lists: string): Call[] {
  const { java, typescript, rust } = sources(root);
  const javaLists = writtenLists('java', java, lists);
  const typescriptLists = writtenLists('typescript', typescript, lists);
  const rustLists = writtenLists('rust', rust, lists);
  return [
    ...JAVA_FAMILIES.map((family): Call => ['java', ...javaLists.files, ...family]),
    ['java-reuse', ...javaLists.files],
    ['context', ...javaLists.facts],
    ['call-sites', ...javaLists.facts],
    ['typescript-lint', ...typescriptLists.files],
    ['typescript-reuse', ...typescriptLists.files],
    ['typescript-structure', ...typescriptLists.files],
    ['context', ...typescriptLists.facts],
    ['call-sites', ...typescriptLists.facts],
    ['rust', ...rustLists.files, '--depth', '--imports'],
    ['rust-structure', RUST_SOURCES],
    ['rust-reuse', RUST_SOURCES],
    ['context', ...rustLists.facts],
    ['call-sites', ...rustLists.facts],
  ];
}

export function recordEngine(engine: string, root: string, recordings: string): number {
  const answers = path.join(recordings, 'answers');
  mkdirSync(answers, { recursive: true });
  const calls = [
    ...recordingCalls(root, answers).map((call, at) => [
      ...call,
      '--out',
      path.join(answers, `${String(at)}.json`),
    ]),
    ['cpd', JAVA_FIXTURES, '--report', path.join(answers, 'cpd.xml')],
  ];
  for (const call of calls) {
    const { status, error } = spawnSync(engine, call, {
      cwd: root,
      env: { ...process.env, LLVM_PROFILE_FILE: path.join(recordings, '%m.profraw') },
      stdio: ['ignore', 'ignore', 'inherit'],
      timeout: CALL_TIMEOUT_MS,
    });
    if (error !== undefined) {
      throw error;
    }
    if (status !== 0) {
      throw new Error(`${call.join(' ')} exited with ${String(status)}`);
    }
  }
  return calls.length;
}

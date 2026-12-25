import { spawnSync } from 'node:child_process';
import { mkdirSync } from 'node:fs';
import path from 'node:path';
import { writeLines } from '../../../shared/filesystem.mts';

type Tracked = (...patterns: readonly string[]) => readonly string[];

type Source = {
  readonly language: 'java' | 'typescript' | 'rust';
  readonly folder: string;
  readonly files: readonly string[];
  readonly every: number;
  readonly fromRoot: string;
  readonly fromFolder: string;
};

export type Recording = {
  readonly engine: string;
  readonly root: string;
  readonly recordings: string;
  readonly tracked: Tracked;
  readonly environment: NodeJS.ProcessEnv;
};

const CALL_TIMEOUT_MS = 900_000;
const JAVA_FIXTURES = 'engine/tests/fixtures';
const RUST_SOURCES = 'engine/src';
const FILES = '--files';
const RULE_FAMILIES = [
  ['_ErrorProne'],
  ['_XPath', '--xpath-rules', 'engine/tests/rules/all.json'],
  ['_SpotBugs'],
  ['_JavacLint'],
  ['Checkstyle'],
];

function sources(tracked: Tracked, lists: string): Record<Source['language'], Source> {
  const typescript = tracked('*.ts', '*.tsx', '*.mts');
  return {
    java: {
      language: 'java',
      folder: JAVA_FIXTURES,
      files: tracked(`${JAVA_FIXTURES}/*.java`),
      every: 3,
      fromRoot: path.join(lists, 'java-from-root.txt'),
      fromFolder: path.join(lists, 'java-from-folder.txt'),
    },
    typescript: {
      language: 'typescript',
      folder: '.',
      files: typescript.filter((file) => !file.split('/').includes('fixtures')),
      every: 8,
      fromRoot: path.join(lists, 'typescript-from-root.txt'),
      fromFolder: path.join(lists, 'typescript-from-folder.txt'),
    },
    rust: {
      language: 'rust',
      folder: RUST_SOURCES,
      files: tracked(`${RUST_SOURCES}/*.rs`),
      every: 2,
      fromRoot: path.join(lists, 'rust-from-root.txt'),
      fromFolder: path.join(lists, 'rust-from-folder.txt'),
    },
  };
}

function writeLists({ language, folder, files, every, fromRoot, fromFolder }: Source): void {
  const chosen = files.filter((_, at) => at % every === 0);
  if (chosen.length === 0) {
    throw new Error(`no ${language} files to record the engine on`);
  }
  writeLines(fromRoot, chosen, (file) => file);
  writeLines(fromFolder, chosen, (file) => path.posix.relative(folder, file));
}

function factCalls({ language, folder, fromFolder }: Source): string[][] {
  return ['context', 'call-sites'].map((command) => [
    command,
    '--language',
    language,
    '--project',
    folder,
    FILES,
    fromFolder,
  ]);
}

export function recordingCalls(tracked: Tracked, lists: string): string[][] {
  const { java, typescript, rust } = sources(tracked, lists);
  for (const source of [java, typescript, rust]) {
    writeLists(source);
  }
  const javaRules = ['java', FILES, java.fromRoot];
  return [
    javaRules,
    ...RULE_FAMILIES.map((family) => [...javaRules, '--rules', ...family]),
    ['java-reuse', FILES, java.fromRoot],
    ...factCalls(java),
    ['typescript-lint', FILES, typescript.fromRoot],
    ['typescript-reuse', FILES, typescript.fromRoot],
    ['typescript-structure', FILES, typescript.fromRoot],
    ...factCalls(typescript),
    ['rust', FILES, rust.fromRoot, '--depth', '--imports'],
    ['rust-structure', RUST_SOURCES],
    ['rust-reuse', RUST_SOURCES],
    ...factCalls(rust),
  ];
}

export function recordEngine(recording: Recording): number {
  const { engine, root, recordings, tracked, environment } = recording;
  const answers = path.join(recordings, 'answers');
  mkdirSync(answers, { recursive: true });
  const calls = [
    ...recordingCalls(tracked, answers).map((call, at) => [
      ...call,
      '--out',
      path.join(answers, `${String(at)}.json`),
    ]),
    ['cpd', JAVA_FIXTURES, '--report', path.join(answers, 'cpd.xml')],
  ];
  for (const call of calls) {
    const { status, error } = spawnSync(engine, call, {
      cwd: root,
      env: { ...environment, LLVM_PROFILE_FILE: path.join(recordings, '%m.profraw') },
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

import { spawnSync } from 'node:child_process';
import { existsSync, mkdirSync, readFileSync, rmSync } from 'node:fs';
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

type RealJava = { readonly folder: string; readonly files: readonly string[] };

type Recording = {
  readonly realJava?: RealJava | undefined;
  readonly engine: string;
  readonly root: string;
  readonly recordings: string;
  readonly tracked: Tracked;
  readonly environment: NodeJS.ProcessEnv;
};

type Place = Pick<Recording, 'root' | 'recordings' | 'environment'>;

type Output = { readonly write: (text: string) => unknown };

type Context = Pick<Recording, 'root' | 'tracked' | 'environment'> & {
  readonly javaFiles: (folder: string) => readonly string[];
  readonly out: Output;
  readonly err: Output;
};

const USAGE_EXIT_CODE = 2;
const CALL_TIMEOUT_MS = 900_000;
const OWN_CHECK_TIMEOUT_MS = 3_600_000;
const OWN_CHECK = ['core/cli.mts', '--all', '--quick', '--no-cache'];
const NO_TOOL_ERRORS = '[]';
const JAVA_FIXTURES = 'engine/tests/fixtures';
const RUST_SOURCES = 'engine/src';
const FILES = '--files';
const REAL_JAVA_EVERY = 4;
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

function realJavaSource({ folder, files }: RealJava, lists: string): Source {
  return {
    language: 'java',
    folder,
    files: files.map((file) => path.posix.join(folder, file)),
    every: REAL_JAVA_EVERY,
    fromRoot: path.join(lists, 'real-java-from-root.txt'),
    fromFolder: path.join(lists, 'real-java-from-folder.txt'),
  };
}

function javaCalls(java: Source): string[][] {
  const rules = ['java', FILES, java.fromRoot];
  return [
    rules,
    ...RULE_FAMILIES.map((family) => [...rules, '--rules', ...family]),
    ['java-reuse', FILES, java.fromRoot],
    ...factCalls(java),
  ];
}

export function recordingCalls(tracked: Tracked, lists: string, realJava?: RealJava): string[][] {
  const { java, typescript, rust } = sources(tracked, lists);
  const javas = realJava === undefined ? [java] : [java, realJavaSource(realJava, lists)];
  for (const source of [...javas, typescript, rust]) {
    writeLists(source);
  }
  return [
    ...javas.flatMap(javaCalls),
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

function recordedStatus(
  program: string,
  call: readonly string[],
  { root, recordings, environment, timeout }: Place & { readonly timeout: number },
): number | undefined {
  const { status, error } = spawnSync(program, call, {
    cwd: root,
    env: { ...environment, LLVM_PROFILE_FILE: path.join(recordings, '%m.profraw') },
    stdio: ['ignore', 'ignore', 'inherit'],
    timeout,
  });
  if (error !== undefined) {
    throw error;
  }
  return status ?? undefined;
}

export function recordEngine(recording: Recording): number {
  const { engine, recordings, tracked, realJava } = recording;
  const answers = path.join(recordings, 'answers');
  mkdirSync(answers, { recursive: true });
  const calls = [
    ...recordingCalls(tracked, answers, realJava).map((call, at) => [
      ...call,
      '--out',
      path.join(answers, `${String(at)}.json`),
    ]),
    ['cpd', JAVA_FIXTURES, '--report', path.join(answers, 'cpd.xml')],
  ];
  for (const call of calls) {
    const status = recordedStatus(engine, call, { ...recording, timeout: CALL_TIMEOUT_MS });
    if (status !== 0) {
      throw new Error(`${call.join(' ')} exited with ${String(status)}`);
    }
  }
  return calls.length;
}

/** Checks this repository with the engine, for the commands that only a whole run calls. Findings are fine. */
export function recordOwnCheck({ engine, ...place }: Omit<Recording, 'tracked'>): void {
  const report = path.join(place.recordings, 'own-check');
  rmSync(report, { recursive: true, force: true });
  const status = recordedStatus(process.execPath, [...OWN_CHECK, '--output', report], {
    ...place,
    environment: { ...place.environment, NITPICKER_ENGINE: engine },
    timeout: OWN_CHECK_TIMEOUT_MS,
  });
  const written = path.join(report, 'tool-errors.json');
  const toolErrors = existsSync(written) ? readFileSync(written, 'utf8').trim() : 'no report';
  if (toolErrors !== NO_TOOL_ERRORS || (status !== 0 && status !== 1)) {
    throw new Error(`the own check exited with ${String(status)}: ${toolErrors}`);
  }
}

export function main(
  args: readonly string[],
  { out, err, javaFiles, ...context }: Context,
): number {
  const [engine, recordings, javaFolder] = args;
  if (engine === undefined || recordings === undefined) {
    err.write(
      'usage: cli.mts <engine built with -Cprofile-generate> <folder for the recordings>' +
        ' [<folder of real Java code>]\n',
    );
    return USAGE_EXIT_CODE;
  }
  const recording = {
    ...context,
    engine: path.resolve(context.root, engine),
    recordings: path.resolve(context.root, recordings),
    realJava:
      javaFolder === undefined ? undefined : { folder: javaFolder, files: javaFiles(javaFolder) },
  };
  const calls = recordEngine(recording);
  recordOwnCheck(recording);
  out.write(`Recorded ${String(calls)} calls of the engine and the check of this repository\n`);
  return 0;
}

import { execFileSync } from 'node:child_process';
import {
  cpSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  realpathSync,
  rmSync,
  symlinkSync,
  writeFileSync,
  appendFileSync,
} from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import {
  CRATE_FILES,
  PANICKING_LOOKUP,
} from '../../languages/rust/adapters/e2e/test-support/rust-fixtures.mts';
import { KOTLIN_BUILD, SWALLOWED_KOTLIN, useKotlin } from './kotlin/kotlin-sample.mts';
import { containedPath } from '../../core/fix/tool-steps/paths/contained-path.mts';

export const REPOSITORY_ROOT = path.resolve(import.meta.dirname, '../..');
const GRADLE_PROJECT = 'languages/java/adapters/fixtures/gradle-project';
const JAVA_CONFIG = `${JSON.stringify({ preset: 'java' })}\n`;
const SWALLOWED_JAVA = `package demo;

public final class Parser {
  public int parse(String text) {
    try {
      return Integer.parseInt(text);
    } catch (NumberFormatException e) {
    }
    return 0;
  }
}
`;
const MAVEN_PLUGINS: readonly (readonly [artifact: string, version: string])[] = [
  ['maven-resources-plugin', '3.3.1'],
  ['maven-compiler-plugin', '3.13.0'],
  ['maven-surefire-plugin', '3.5.2'],
];
const PINNED_MAVEN_PLUGINS = `<build><plugins>${MAVEN_PLUGINS.map(
  ([artifact, version]) =>
    `<plugin><artifactId>${artifact}</artifactId><version>${version}</version></plugin>`,
).join('')}</plugins></build>
</project>`;
const NODE_GITIGNORE = '/node_modules\nreports/\n';
const RUST_CRATE = {
  ...CRATE_FILES,
  '.gitignore': 'target/\nreports/\n',
  'nitpicker.config.json': '{"preset":"rust","disable":["mutation","rust-dependencies"]}\n',
  'Cargo.lock': 'version = 3\n\n[[package]]\nname = "shop"\nversion = "0.1.0"\n',
};
const SWALLOWED_SCRIPT = `export function parse(text) {
  try {
    return JSON.parse(text);
  } catch (error) {}
  return 0;
}
`;
const SWALLOWED_PYTHON = `def parse(text: str) -> int:
    try:
        return int(text)
    except ValueError:
        pass
    return 0
`;

type Files = Readonly<Record<string, string>>;

type SampleChange = { readonly files?: Files; readonly append?: Files };

export type Sample = {
  readonly allExitCode: number;
  readonly sources: readonly string[];
  readonly removed?: readonly string[];
  readonly files?: Files;
  readonly replaced?: Readonly<Record<string, readonly [string, string]>>;
  readonly linkNodeModules: boolean;
  readonly pythonEnvironment?: readonly string[];
  readonly change: SampleChange;
};

export type SampleRepository = {
  readonly root: string;
  readonly change: () => void;
  readonly remove: () => void;
};

const SAMPLES: Readonly<Record<string, Sample>> = {
  typescript: {
    allExitCode: 0,
    sources: ['languages/typescript/preset/fixtures/strict-clean'],
    files: { '.gitignore': NODE_GITIGNORE },
    linkNodeModules: true,
    change: {
      append: {
        'src/main/features/greeting/domain/greet.ts':
          "\nexport const widened = ['a'] as readonly string[];\n",
      },
    },
  },
  jest: {
    allExitCode: 0,
    sources: ['languages/javascript/preset/fixtures/jest-project'],
    files: { '.gitignore': NODE_GITIGNORE },
    linkNodeModules: true,
    change: { files: { 'src/main/features/greeting/domain/parse.js': SWALLOWED_SCRIPT } },
  },
  mocha: {
    allExitCode: 0,
    sources: ['languages/javascript/preset/fixtures/mocha-dom-clean'],
    files: { '.gitignore': NODE_GITIGNORE },
    linkNodeModules: true,
    change: { files: { 'src/main/features/greeting/domain/parse.js': SWALLOWED_SCRIPT } },
  },
  gradle: {
    allExitCode: 1,
    linkNodeModules: false,
    sources: [GRADLE_PROJECT],
    files: { '.gitignore': 'build/\n.gradle/\nreports/\n', 'nitpicker.config.json': JAVA_CONFIG },
    change: { files: { 'src/main/java/demo/Parser.java': SWALLOWED_JAVA } },
  },
  kotlin: {
    allExitCode: 1,
    linkNodeModules: false,
    sources: ['languages/java/adapters/fixtures/kotlin-project'],
    replaced: { [KOTLIN_BUILD]: ['coroutines-core:1.10.2', 'coroutines-core:1.8.1'] },
    files: {
      '.gitignore': 'build/\n.gradle/\n.kotlin/\nreports/\n',
      'nitpicker.config.json': '{"preset":"kotlin"}\n',
    },
    change: { files: { 'src/main/kotlin/demo/Parser.kt': SWALLOWED_KOTLIN } },
  },
  rust: {
    allExitCode: 0,
    sources: [],
    files: RUST_CRATE,
    linkNodeModules: false,
    change: {
      files: { 'src/lookup.rs': PANICKING_LOOKUP },
      append: { 'src/lib.rs': 'pub mod lookup;\n' },
    },
  },
  maven: {
    allExitCode: 1,
    linkNodeModules: false,
    sources: [GRADLE_PROJECT, 'languages/java/maven/fixtures/single'],
    removed: ['build.gradle', 'settings.gradle'],
    replaced: { 'pom.xml': ['</project>', PINNED_MAVEN_PLUGINS] },
    files: { '.gitignore': 'target/\nreports/\n', 'nitpicker.config.json': JAVA_CONFIG },
    change: { files: { 'src/main/java/demo/Parser.java': SWALLOWED_JAVA } },
  },
  python: {
    allExitCode: 1,
    linkNodeModules: false,
    sources: ['languages/python/adapters/fixtures/python-project'],
    files: {
      '.gitignore': '.venv/\n__pycache__/\n.pytest_cache/\n.ruff_cache/\nmutants/\nreports/\n',
    },
    pythonEnvironment: ['-e', '.', 'coverage', 'mutmut', 'mypy', 'pytest', 'ruff'],
    change: { files: { 'src/demo/parser.py': SWALLOWED_PYTHON } },
  },
};

const COMMAND_TIMEOUT_MS = 30 * 60 * 1000;

const GIT_IDENTITY = [
  '-c',
  'user.name=nitpicker',
  '-c',
  'user.email=nitpicker@example.com',
  '-c',
  'commit.gpgsign=false',
];

function runCommand(command: string, args: readonly string[], cwd: string): string {
  return execFileSync(command, args, {
    cwd,
    encoding: 'utf8',
    stdio: ['ignore', 'pipe', 'inherit'],
    timeout: COMMAND_TIMEOUT_MS,
  });
}

function runGit(args: readonly string[], cwd: string): string {
  return runCommand('git', [...GIT_IDENTITY, ...args], cwd);
}

function writeFiles(root: string, files: Files = {}): void {
  for (const [name, text] of Object.entries(files)) {
    const file = containedPath(root, name);
    mkdirSync(path.dirname(file), { recursive: true });
    writeFileSync(file, text);
  }
}

function applyChange(root: string, { files, append = {} }: SampleChange): void {
  writeFiles(root, files);
  for (const [name, text] of Object.entries(append)) {
    appendFileSync(containedPath(root, name), text);
  }
}

function commitAll(root: string, message: string): void {
  runGit(['add', '-A'], root);
  runGit(['commit', '-q', '-m', message], root);
}

function installPythonEnvironment(root: string, packages: readonly string[]): void {
  runCommand('uv', ['venv', '-q', '.venv'], root);
  runCommand('uv', ['pip', 'install', '-q', '--python', '.venv', ...packages], root);
}

function installPackages(root: string, packages: readonly string[]): void {
  runCommand(
    'npm',
    ['install', '--save-dev', '--no-audit', '--no-fund', '--legacy-peer-deps', ...packages],
    root,
  );
}

function copySample(root: string, sample: Sample): void {
  for (const source of sample.sources) {
    cpSync(containedPath(REPOSITORY_ROOT, source), root, { recursive: true });
  }
  for (const removed of sample.removed ?? []) {
    rmSync(containedPath(root, removed));
  }
  writeFiles(root, sample.files);
  for (const [name, [from, to]] of Object.entries(sample.replaced ?? {})) {
    const file = containedPath(root, name);
    writeFileSync(
      file,
      readFileSync(file, 'utf8').replace(from, () => to),
    );
  }
  if (sample.linkNodeModules) {
    symlinkSync(
      path.join(REPOSITORY_ROOT, 'node_modules'),
      path.join(root, 'node_modules'),
      'junction',
    );
  }
}

export function sampleNamed(name: string): Sample {
  const sample = SAMPLES[name];
  if (!Object.hasOwn(SAMPLES, name) || sample === undefined) {
    throw new Error(`Unknown sample ${name}; choose one of ${Object.keys(SAMPLES).join(', ')}`);
  }
  return sample;
}

export function createSampleRepository(
  name: string,
  packages: readonly string[] = [],
  kotlin?: string,
): SampleRepository {
  const found = sampleNamed(name);
  const sample = packages.length > 0 ? { ...found, linkNodeModules: false } : found;
  const root = realpathSync.native(
    mkdtempSync(path.join(tmpdir(), `nitpicker platform é ${name}-`)),
  );
  copySample(root, sample);
  if (kotlin !== undefined) {
    useKotlin(root, kotlin);
  }
  if (packages.length > 0) {
    installPackages(root, packages);
  }
  runGit(['init', '-q'], root);
  runGit(['symbolic-ref', 'HEAD', 'refs/heads/main'], root);
  commitAll(root, 'sample');
  if (sample.pythonEnvironment !== undefined) {
    installPythonEnvironment(root, sample.pythonEnvironment);
  }
  return {
    root,
    change() {
      runGit(['checkout', '-q', '-b', 'change'], root);
      applyChange(root, sample.change);
      commitAll(root, 'change');
    },
    remove() {
      rmSync(root, { recursive: true, force: true, maxRetries: 3, retryDelay: 500 });
    },
  };
}

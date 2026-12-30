import { execFileSync, spawnSync } from 'node:child_process';
import {
  cpSync,
  existsSync,
  mkdtempSync,
  readFileSync,
  realpathSync,
  rmSync,
  symlinkSync,
  writeFileSync,
} from 'node:fs';
import { devNull, tmpdir } from 'node:os';
import path from 'node:path';
import { insideFolder } from '../../../shared/paths/contained-path.mts';
import { GIT_TIMEOUT_MS, TOOL_TIMEOUT_MS } from '../../../shared/processes/deadlines.mts';
import { fieldOf, listOf, numberOr, parseJson, textOf } from '../../../shared/values/readers.mts';
import { MAX_OUTPUT, type Engine } from '../calls.mts';
import { keyed, onSpot, type Keyed } from '../evaluate.mts';
import type { Case, Proof } from '../manifest.mts';
import type { Finding, Observation } from '../observe.mts';
import { checkout, lineReader, remove, type Store, type Version } from '../sources.mts';

export type GateRun = {
  readonly engine: Engine;
  readonly store: Store;
  readonly proof: Proof;
  readonly one: Case;
  readonly version: Version;
};

type Seen = { readonly others: readonly Keyed[]; readonly unread: readonly string[] };

const MODULES = 'node_modules';
const TYPESCRIPT = 'typescript';
const PLAIN_PACKAGE = '{"name":"case","private":true}\n';
const PLAIN_TSCONFIG = '{"compilerOptions":{"strict":true,"noEmit":true}}\n';
const PLAIN_POM =
  '<project><modelVersion>4.0.0</modelVersion><groupId>proof</groupId><artifactId>case</artifactId><version>1</version></project>\n';
const BUILD_FILES: readonly string[] = [
  'pom.xml',
  'build.gradle',
  'build.gradle.kts',
  'settings.gradle',
  'settings.gradle.kts',
];
const UNCHECKED_FOLDERS: readonly string[] = [
  'bench',
  'benchmark',
  'benchmarks',
  'build',
  'coverage',
  'dist',
  'docs',
  'example',
  'examples',
  'generated',
  'out',
  'reports',
  'target',
  MODULES,
];

function within(project: string, file: string): string {
  return insideFolder(project, file, 'case file');
}

function write(project: string, file: string, text: string): void {
  const target = within(project, file);
  rmSync(target, { force: true });
  writeFileSync(target, text);
}

function configure(proof: Proof, project: string): void {
  const typescript = proof.language === TYPESCRIPT;
  const layout = typescript ? { layout: { sourceRoots: ['.'] } } : {};
  write(
    project,
    'nitpicker.config.json',
    `${JSON.stringify({ preset: proof.language, ...layout })}\n`,
  );
  if (
    proof.language === 'java' &&
    !proof.gate.includes('java') &&
    !BUILD_FILES.some((file) => existsSync(within(project, file)))
  ) {
    write(project, 'pom.xml', PLAIN_POM);
  }
  if (!typescript) {
    return;
  }
  write(project, 'tsconfig.json', PLAIN_TSCONFIG);
  if (!existsSync(within(project, 'package.json'))) {
    write(project, 'package.json', PLAIN_PACKAGE);
  }
}

function isolated({ environment }: Engine): Readonly<NodeJS.ProcessEnv> {
  return { ...environment, GIT_CONFIG_GLOBAL: devNull, GIT_CONFIG_NOSYSTEM: '1' };
}

function prepare({ engine, proof }: GateRun, project: string): void {
  configure(proof, project);
  const identity = ['-c', 'user.name=proof', '-c', 'user.email=proof@example.invalid'];
  const options = {
    cwd: project,
    env: isolated(engine),
    stdio: 'ignore',
    timeout: GIT_TIMEOUT_MS,
  } as const;
  execFileSync('git', ['init', '--quiet'], options);
  execFileSync('git', ['add', '--all', '--force'], options);
  execFileSync(
    'git',
    [...identity, 'commit', '--quiet', '--allow-empty', '--message', 'case'],
    options,
  );
  const modules = within(project, MODULES);
  if (proof.language === TYPESCRIPT && !existsSync(modules)) {
    writeFileSync(within(project, '.git/info/exclude'), `${MODULES}\n`);
    symlinkSync(insideFolder(engine.root, MODULES, 'case file'), modules, 'junction');
  }
}

function ownName(rule: string, id: string): boolean {
  return rule === id || rule === `nitpicker/${id}`;
}

function portable(message: string, folders: readonly string[]): string {
  return folders.reduce((text, folder) => text.replaceAll(`${folder}${path.sep}`, ''), message);
}

function findingsOf(proof: Proof, report: unknown, folders: readonly string[]): Finding[] {
  return listOf(report)
    .filter((row) => !proof.rules.some((id) => ownName(textOf(fieldOf(row, 'rule')), id)))
    .map((row) => ({
      file: textOf(fieldOf(row, 'path')),
      rule: `${textOf(fieldOf(row, 'tool'))}/${textOf(fieldOf(row, 'rule'))}`,
      line: numberOr(fieldOf(fieldOf(row, 'location'), 'line'), 0),
      column: numberOr(fieldOf(fieldOf(row, 'location'), 'column'), 0),
      message: portable(textOf(fieldOf(row, 'message')), folders),
    }));
}

function failuresOf(errors: unknown): string[] {
  return listOf(errors).map((error) => {
    const rule = fieldOf(error, 'rule');
    return `the gate's ${textOf(fieldOf(error, 'tool'))}${rule === undefined ? '' : ` (${textOf(rule)})`}`;
  });
}

function gateRun(run: GateRun, project: string, out: string): Observation {
  const { engine, proof } = run;
  const analyzers = proof.gate.flatMap((name) => ['--analyzer', name]);
  const done = spawnSync(
    process.execPath,
    [engine.gate, '--all', '--metrics', '--quick', '--no-cache', '--output', out, ...analyzers],
    {
      cwd: project,
      encoding: 'utf8',
      env: { ...isolated(engine), NITPICKER_ENGINE: engine.binary },
      maxBuffer: MAX_OUTPUT,
      timeout: TOOL_TIMEOUT_MS,
    },
  );
  const report = path.join(out, 'findings.json');
  if (!existsSync(report)) {
    throw new Error(`the gate failed (${String(done.status)}): ${done.stderr}`);
  }
  const errors = path.join(out, 'tool-errors.json');
  return {
    findings: findingsOf(proof, parseJson(readFileSync(report, 'utf8')), [
      realpathSync(project),
      project,
      engine.root,
    ]),
    unread: existsSync(errors) ? failuresOf(parseJson(readFileSync(errors, 'utf8'))) : [],
  };
}

function reportedAlready(found: Finding, known: readonly Finding[]): boolean {
  const name = found.rule.replace(/^[^/]+\//u, '');
  return known.some(
    (other) => other.file === found.file && other.line === found.line && ownName(name, other.rule),
  );
}

function skipped(proof: Proof, one: Case): string[] {
  if (proof.language !== TYPESCRIPT) {
    return [];
  }
  return one.at
    .filter(({ file }) =>
      file
        .split('/')
        .slice(0, -1)
        .some((folder) => UNCHECKED_FOLDERS.includes(folder)),
    )
    .map(({ file }) => `the gate does not lint ${file}`);
}

export function gateOthers(run: GateRun, known: readonly Finding[]): Seen {
  const { store, proof, one, version } = run;
  const files = [...new Set([...one.files, ...one.gateFiles])];
  const plain = { ...proof, types: false };
  const found = checkout(store, { proof: plain, one: { ...one, files }, version });
  const scratch = mkdtempSync(`${tmpdir()}${path.sep}rule-proof-gate-`);
  try {
    const project = path.join(scratch, 'project');
    cpSync(found.dir, project, { recursive: true, verbatimSymlinks: true });
    prepare(run, project);
    const observed = gateRun(run, project, path.join(scratch, 'out'));
    const onProblem = observed.findings.filter(
      (finding) => onSpot(finding, one.at) && !reportedAlready(finding, known),
    );
    const others = keyed({ findings: onProblem, unread: [] }, lineReader(found));
    return { others, unread: [...observed.unread, ...skipped(proof, one)] };
  } finally {
    rmSync(scratch, { recursive: true, force: true });
    remove(found);
  }
}

import { readFileSync } from 'node:fs';
import path from 'node:path';
import { insideFolder } from '../../shared/paths/contained-path.mts';
import {
  fieldOf,
  fieldsOf,
  listOf,
  parseJson,
  textOf,
  textsOf,
} from '../../shared/values/readers.mts';

export type Spot = { readonly file: string; readonly lines: readonly [number, number] };
export type Jar = { readonly url: string; readonly sha256: string };
type Package = Jar & { readonly name: string };
type Kind = 'fix' | 'sample' | 'seeded';

export type Case = {
  readonly name: string;
  readonly kind: Kind;
  readonly repo: string;
  readonly commit: string;
  readonly fixed: string;
  readonly base: string | undefined;
  readonly files: readonly string[];
  readonly at: readonly Spot[];
  readonly patch: string | undefined;
  readonly classpath: readonly Jar[];
  readonly runtimeClasspath: readonly Jar[];
  readonly fixedRuntimeClasspath: readonly Jar[];
  readonly processors: boolean;
  readonly gateFiles: readonly string[];
  readonly packages: readonly Package[];
  readonly paths: Readonly<Record<string, readonly string[]>>;
};

export type Language = 'java' | 'typescript' | 'rust';
type Runner = 'engine' | 'effects' | 'command' | 'script';

export type Proof = {
  readonly id: string;
  readonly folder: string;
  readonly language: Language;
  readonly runner: Runner;
  readonly command: readonly string[];
  readonly engineArgs: readonly string[];
  readonly gate: readonly string[];
  readonly fact: boolean;
  readonly types: boolean;
  readonly rules: readonly string[];
  readonly cases: readonly Case[];
};

export type Verdict = 'true' | 'false' | 'debatable' | 'same' | 'unrelated' | 'other';
export type Judgements = Readonly<
  Record<string, { readonly verdict: Verdict; readonly reason: string }>
>;

const VERDICTS: readonly Verdict[] = ['true', 'false', 'debatable', 'same', 'unrelated', 'other'];
const KINDS: readonly Kind[] = ['fix', 'sample', 'seeded'];
const TYPESCRIPT = 'typescript';
const ENGINE = 'engine';
const LANGUAGES: readonly Language[] = ['java', TYPESCRIPT, 'rust'];
const COMMAND: Runner = 'command';
const RUNNERS: readonly Runner[] = [ENGINE, 'effects', COMMAND, 'script'];
const OWN_COMMAND: Readonly<Record<Runner, boolean>> = {
  engine: false,
  effects: false,
  command: true,
  script: true,
};
const COMMIT = /^[0-9a-f]{40}$/u;
const SHA256 = /^[0-9a-f]{64}$/u;
const PACKAGE = /^(?:@[a-z0-9][\w.-]*\/)?[a-z0-9][\w.-]*$/iu;
const ANALYZER = /^[a-z][a-z-]*$/u;

function required(condition: boolean, message: string): void {
  if (!condition) {
    throw new Error(message);
  }
}

function oneOf<Value extends string>(
  values: readonly Value[],
  found: unknown,
  what: string,
): Value {
  const match = values.find((value) => value === found);
  if (match === undefined) {
    throw new Error(`${what} must be one of ${values.join(', ')}, not ${textOf(found)}`);
  }
  return match;
}

function inside(file: string, what: string): string {
  const parts = file.split('/');
  required(
    file !== '' && !path.isAbsolute(file) && !parts.includes('..') && !/^[-:]/u.test(file),
    `${what}: ${file} is not a path inside the repository`,
  );
  return file;
}

function spotOf(value: unknown, what: string): Spot {
  const [first, last] = listOf(fieldOf(value, 'lines')).map(Number);
  if (first === undefined || last === undefined || !(first >= 1 && last >= first)) {
    throw new Error(`${what}: at.lines`);
  }
  return { file: inside(textOf(fieldOf(value, 'file')), what), lines: [first, last] };
}

function jarOf(value: unknown, what: string): Jar {
  const url = textOf(fieldOf(value, 'url'));
  const sha256 = textOf(fieldOf(value, 'sha256'));
  required(
    url.startsWith('https://') && SHA256.test(sha256),
    `${what}: classpath and packages need https url and sha256`,
  );
  return { url, sha256 };
}

function jarsOf(value: unknown, key: string, what: string): Jar[] {
  return listOf(fieldOf(value, key)).map((jar) => jarOf(jar, what));
}

function packageOf(value: unknown, what: string): Package {
  const name = textOf(fieldOf(value, 'name'));
  required(PACKAGE.test(name), `${what}: ${name} is not a package name`);
  return { name, ...jarOf(value, what) };
}

function pathsOf(value: unknown, what: string): Case['paths'] {
  return Object.fromEntries(
    Object.entries(fieldsOf(value)).map(([alias, targets]) => [
      alias,
      textsOf(targets).map((target) => `./${inside(target, what)}`),
    ]),
  );
}

function commitIn(value: unknown, key: string, what: string): string | undefined {
  const found = fieldOf(value, key);
  if (found === undefined) {
    return undefined;
  }
  const commit = textOf(found);
  required(COMMIT.test(commit), `${what}: ${key} must be 40 hex digits`);
  return commit;
}

function requireKind(one: Case, fixed: string | undefined, what: string): void {
  required(one.kind === 'sample' || one.at.length > 0, `${what}: a ${one.kind} case needs at`);
  required(one.kind !== 'fix' || fixed !== undefined, `${what}: a fix case needs the fixed commit`);
  required(one.kind !== 'seeded' || one.patch !== undefined, `${what}: a seeded case needs patch`);
}

function languageOf(found: unknown, what: string): Language {
  return oneOf(LANGUAGES, found === 'typescript-lint' ? TYPESCRIPT : found, what);
}

function caseOf(value: unknown): Case {
  const name = textOf(fieldOf(value, 'name'));
  const what = `case ${name}`;
  const patch = fieldOf(value, 'patch');
  const kind = oneOf(KINDS, fieldOf(value, 'kind'), `${what}: kind`);
  const repo = textOf(fieldOf(value, 'repo'));
  const commit = commitIn(value, 'commit', what) ?? '';
  const fixed = commitIn(value, 'fixed', what);
  const one: Case = {
    name,
    kind,
    repo,
    commit,
    fixed: fixed ?? commit,
    base: commitIn(value, 'base', what),
    files: textsOf(fieldOf(value, 'files')).map((file) => inside(file, what)),
    at: listOf(fieldOf(value, 'at')).map((spot) => spotOf(spot, what)),
    patch: patch === undefined ? undefined : inside(textOf(patch), what),
    classpath: jarsOf(value, 'classpath', what),
    runtimeClasspath: jarsOf(value, 'runtimeClasspath', what),
    fixedRuntimeClasspath: jarsOf(value, 'fixedRuntimeClasspath', what),
    processors: fieldOf(value, 'processors') === true,
    gateFiles: textsOf(fieldOf(value, 'gateFiles')).map((file) => inside(file, what)),
    packages: listOf(fieldOf(value, 'packages')).map((entry) => packageOf(entry, what)),
    paths: pathsOf(fieldOf(value, 'paths'), what),
  };
  required(/^(?:https|file):\/\//u.test(one.repo), `${what}: repo must be an https URL`);
  required(one.commit !== '', `${what}: commit must be 40 hex digits`);
  required(one.files.length > 0, `${what}: files is empty`);
  requireKind(one, fixed, what);
  return one;
}

function requireRunner(proof: Proof): void {
  const { id, runner } = proof;
  const own = OWN_COMMAND[runner];
  required(!own || proof.command.length > 0, `${id}: the ${runner} runner needs command`);
  required(
    own || proof.cases.every((one) => one.base === undefined),
    `${id}: only the command and script runners can compare with a base commit`,
  );
  required(
    !proof.types || (runner === ENGINE && proof.language === TYPESCRIPT),
    `${id}: types is for the engine's TypeScript rules`,
  );
  required(
    proof.types ||
      proof.cases.every((one) => one.packages.length === 0 && Object.keys(one.paths).length === 0),
    `${id}: packages and paths need types`,
  );
}

export function proofOf(text: string, folder: string): Proof {
  const value = parseJson(text);
  const id = path.basename(folder);
  const proof: Proof = {
    id,
    folder,
    language: languageOf(fieldOf(value, 'language'), `${id}: language`),
    runner: oneOf(RUNNERS, fieldOf(value, 'runner') ?? ENGINE, `${id}: runner`),
    command: textsOf(fieldOf(value, 'command')),
    engineArgs: textsOf(fieldOf(value, 'engineArgs')),
    gate: textsOf(fieldOf(value, 'gate')),
    fact: fieldOf(value, 'fact') === true,
    types: fieldOf(value, 'types') === true,
    rules: textsOf(fieldOf(value, 'rules')),
    cases: listOf(fieldOf(value, 'cases')).map(caseOf),
  };
  required(proof.rules.length > 0, `${id}: rules is empty`);
  required(proof.cases.length > 0, `${id}: cases is empty`);
  required(
    new Set(proof.cases.map((one) => one.name)).size === proof.cases.length,
    `${id}: two cases share a name`,
  );
  requireRunner(proof);
  required(!proof.fact || proof.gate.length === 0, `${id}: a fact is not compared with the gate`);
  required(
    proof.gate.every((name) => ANALYZER.test(name)),
    `${id}: gate takes analyzer names`,
  );
  return proof;
}

export function judgementsOf(text: string): Judgements {
  return Object.fromEntries(
    Object.entries(fieldsOf(parseJson(text))).map(([key, value]) => {
      const reason = textOf(fieldOf(value, 'reason') ?? '');
      required(reason !== '', `judgement ${key} has no reason`);
      return [
        key,
        { verdict: oneOf(VERDICTS, fieldOf(value, 'verdict'), `judgement ${key}`), reason },
      ];
    }),
  );
}

export function readProof(folder: string): Proof {
  const file = insideFolder(folder, 'proof.json', 'proof file');
  return proofOf(readFileSync(file, 'utf8'), folder);
}

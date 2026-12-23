import { readFileSync } from 'node:fs';
import path from 'node:path';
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
export type Kind = 'fix' | 'sample' | 'seeded';

export type Case = {
  readonly name: string;
  readonly kind: Kind;
  readonly repo: string;
  readonly commit: string;
  readonly fixed: string | undefined;
  readonly base: string | undefined;
  readonly files: readonly string[];
  readonly at: readonly Spot[];
  readonly patch: string | undefined;
  readonly classpath: readonly Jar[];
};

export type Language = 'java' | 'typescript' | 'rust';
export type Runner = 'engine' | 'effects' | 'command' | 'script';

export type Proof = {
  readonly id: string;
  readonly folder: string;
  readonly language: Language;
  readonly runner: Runner;
  readonly command: readonly string[];
  readonly engineArgs: readonly string[];
  readonly rules: readonly string[];
  readonly cases: readonly Case[];
};

export type Verdict = 'true' | 'false' | 'debatable' | 'same' | 'unrelated';
export type Judgements = Readonly<
  Record<string, { readonly verdict: Verdict; readonly reason: string }>
>;

const VERDICTS: readonly Verdict[] = ['true', 'false', 'debatable', 'same', 'unrelated'];
const KINDS: readonly Kind[] = ['fix', 'sample', 'seeded'];
const LANGUAGES: readonly Language[] = ['java', 'typescript', 'rust'];
const RUNNERS: readonly Runner[] = ['engine', 'effects', 'command', 'script'];
const COMMIT = /^[0-9a-f]{40}$/u;
const SHA256 = /^[0-9a-f]{64}$/u;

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
  required(
    first !== undefined && last !== undefined && first >= 1 && last >= first,
    `${what}: at.lines`,
  );
  return { file: inside(textOf(fieldOf(value, 'file')), what), lines: [first ?? 0, last ?? 0] };
}

function jarOf(value: unknown, what: string): Jar {
  const url = textOf(fieldOf(value, 'url'));
  const sha256 = textOf(fieldOf(value, 'sha256'));
  required(
    url.startsWith('https://') && SHA256.test(sha256),
    `${what}: classpath needs https url and sha256`,
  );
  return { url, sha256 };
}

function caseOf(value: unknown): Case {
  const name = textOf(fieldOf(value, 'name'));
  const what = `case ${name}`;
  const kind = oneOf(KINDS, fieldOf(value, 'kind'), `${what}: kind`);
  const repo = textOf(fieldOf(value, 'repo'));
  const commit = textOf(fieldOf(value, 'commit'));
  const fixed = fieldOf(value, 'fixed');
  const patch = fieldOf(value, 'patch');
  const base = fieldOf(value, 'base');
  const files = textsOf(fieldOf(value, 'files')).map((file) => inside(file, what));
  const at = listOf(fieldOf(value, 'at')).map((spot) => spotOf(spot, what));
  required(/^(?:https|file):\/\//u.test(repo), `${what}: repo must be an https URL`);
  required(COMMIT.test(commit), `${what}: commit must be 40 hex digits`);
  required(files.length > 0, `${what}: files is empty`);
  required(kind === 'sample' || at.length > 0, `${what}: a ${kind} case needs at`);
  required(base === undefined || COMMIT.test(textOf(base)), `${what}: base must be 40 hex digits`);
  required(
    fixed === undefined || COMMIT.test(textOf(fixed)),
    `${what}: fixed must be 40 hex digits`,
  );
  required(
    kind !== 'fix' || base !== undefined || fixed !== undefined,
    `${what}: a fix case needs the fixed commit`,
  );
  required(kind !== 'seeded' || patch !== undefined, `${what}: a seeded case needs patch`);
  return {
    name,
    kind,
    repo,
    commit,
    fixed: fixed === undefined ? undefined : textOf(fixed),
    base: base === undefined ? undefined : textOf(base),
    files,
    at,
    patch: patch === undefined ? undefined : inside(textOf(patch), what),
    classpath: listOf(fieldOf(value, 'classpath')).map((jar) => jarOf(jar, what)),
  };
}

export function proofOf(text: string, folder: string): Proof {
  const value = parseJson(text);
  const id = path.basename(folder);
  const runner = oneOf(RUNNERS, fieldOf(value, 'runner') ?? 'engine', `${id}: runner`);
  const command = textsOf(fieldOf(value, 'command'));
  const rules = textsOf(fieldOf(value, 'rules'));
  const cases = listOf(fieldOf(value, 'cases')).map(caseOf);
  required(rules.length > 0, `${id}: rules is empty`);
  required(cases.length > 0, `${id}: cases is empty`);
  required(
    new Set(cases.map((one) => one.name)).size === cases.length,
    `${id}: two cases share a name`,
  );
  const own = runner === 'command' || runner === 'script';
  required(!own || command.length > 0, `${id}: the ${runner} runner needs command`);
  required(
    own || cases.every((one) => one.base === undefined),
    `${id}: only the command and script runners can compare with a base commit`,
  );
  return {
    id,
    folder,
    language: oneOf(LANGUAGES, fieldOf(value, 'language'), `${id}: language`),
    runner,
    command,
    engineArgs: textsOf(fieldOf(value, 'engineArgs')),
    rules,
    cases,
  };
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
  return proofOf(readFileSync(path.join(folder, 'proof.json'), 'utf8'), folder);
}

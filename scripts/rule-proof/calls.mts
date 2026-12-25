import { execFileSync } from 'node:child_process';
import { appendFileSync, mkdirSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { insideFolder } from '../../shared/paths/contained-path.mts';
import { TOOL_TIMEOUT_MS } from '../../shared/processes/deadlines.mts';
import { fieldOf, listOf, parseJson, textOf } from '../../shared/values/readers.mts';
import { type Proof } from './manifest.mts';
import type { Checkout } from './sources.mts';

export type Engine = {
  readonly binary: string;
  readonly xpathRules: string;
  readonly root: string;
  readonly gate: string;
  readonly javac: string;
  readonly valgrind: string;
  readonly compiler: string | undefined;
  readonly environment: Readonly<NodeJS.ProcessEnv>;
};

export type Selection = 'proven' | 'others';
export type Target = {
  readonly engine: Engine;
  readonly proof: Proof;
  readonly found: Checkout;
  readonly processors: boolean;
};
export type Call = {
  readonly args: readonly string[];
  readonly out: string;
  readonly binary?: string;
};

export const MAX_OUTPUT = 256 * 1024 * 1024;

const UNCOMPARED_GROUPS: readonly string[] = ['custom', 'development', 'group', 'typescript-typed'];
const RULES_FLAG = '--rules';
const XPATH_FLAG = '--xpath-rules';
const PROVEN: Selection = 'proven';
const CASE_FILE = 'case file';

function listedRules({ engine, proof }: Target): string[] {
  const xpath = proof.language === 'java' ? [XPATH_FLAG, engine.xpathRules] : [];
  const listed = execFileSync(
    engine.binary,
    ['list-rules', '--language', proof.language, '--json', ...xpath],
    {
      encoding: 'utf8',
      maxBuffer: MAX_OUTPUT,
      timeout: TOOL_TIMEOUT_MS,
    },
  );
  return listOf(parseJson(listed))
    .filter((rule) => !UNCOMPARED_GROUPS.includes(textOf(fieldOf(rule, 'group'))))
    .map((rule) => textOf(fieldOf(rule, 'id')))
    .filter((id) => !(id.startsWith('_') || proof.rules.includes(id)));
}

function writeList(file: string, lines: readonly string[]): string {
  writeFileSync(file, '');
  for (const line of lines) {
    appendFileSync(file, `${line}\n`);
  }
  return file;
}

function ownCall({ engine, proof, found }: Target, scratch: string): Call {
  const out = path.join(scratch, 'report.json');
  const values: Readonly<Record<string, string>> = {
    '{list}': writeList(path.join(scratch, 'files.txt'), found.every),
    '{out}': out,
    '{dir}': found.dir,
    '{classpath}': found.jars.join(path.delimiter),
    '{base}': found.base?.dir ?? '',
    '{baseList}': writeList(path.join(scratch, 'base-files.txt'), found.base?.every ?? []),
  };
  const words = proof.command.map((word) => values[word] ?? word);
  if (proof.runner !== 'script') {
    return { args: [...words, ...proof.engineArgs], out };
  }
  const [script = '', ...rest] = words;
  return {
    binary: process.execPath,
    args: [insideFolder(engine.root, script, CASE_FILE), ...rest],
    out,
  };
}

function ruleArgs(target: Target, selection: Selection): string[] {
  const { proof } = target;
  if (selection === PROVEN) {
    return [RULES_FLAG, proof.rules.join(',')];
  }
  if (proof.language === 'rust') {
    return [];
  }
  const rules = listedRules(target);
  if (rules.length === 0) {
    throw new Error(`the engine lists no ${proof.language} rule to compare with`);
  }
  return [RULES_FLAG, rules.join(',')];
}

function jarArgs(flag: string, jars: readonly string[]): string[] {
  return jars.length > 0 ? [flag, jars.join(path.delimiter)] : [];
}

function javaArgs({ engine, found }: Target): string[] {
  return [
    ...[XPATH_FLAG, engine.xpathRules],
    ...jarArgs('--classpath', found.jars),
    ...jarArgs('--main-classpath', found.runtimeJars),
  ];
}

function typesArgs({ engine, found }: Target, selection: Selection): string[] {
  if (found.project === undefined || selection !== PROVEN) {
    return [];
  }
  if (engine.compiler === undefined) {
    throw new Error('a proof with types needs the TypeScript 7 compiler: run npm ci');
  }
  return ['--compiler', engine.compiler, '--project', found.project];
}

function languageCall(target: Target, scratch: string, selection: Selection): Call {
  const { proof, found } = target;
  const out = path.join(scratch, 'report.json');
  const typescript = proof.language === 'typescript';
  const lines = found.files.map((file) =>
    typescript ? `${insideFolder(found.dir, file, CASE_FILE)}\t${file}` : file,
  );
  const list = writeList(path.join(scratch, 'files.txt'), lines);
  const command = typescript ? 'typescript-lint' : proof.language;
  const java = proof.language === 'java' ? javaArgs(target) : [];
  const rules = ruleArgs(target, selection);
  const types = typesArgs(target, selection);
  return {
    args: [
      command,
      '--files',
      list,
      ...rules,
      '--out',
      out,
      ...proof.engineArgs,
      ...java,
      ...types,
    ],
    out,
  };
}

function compile({ engine, found }: Target, classes: string, processors: boolean): void {
  mkdirSync(classes, { recursive: true });
  const classpath = found.jars.length > 0 ? ['-classpath', found.jars.join(path.delimiter)] : [];
  execFileSync(
    engine.javac,
    [
      '-d',
      classes,
      processors ? '-proc:full' : '-proc:none',
      '-nowarn',
      '-g',
      ...classpath,
      ...found.files,
    ],
    {
      cwd: found.dir,
      stdio: 'ignore',
      timeout: TOOL_TIMEOUT_MS,
    },
  );
}

function resourceFolders({ found }: Target): string[] {
  const others = found.every.filter((file) => !found.files.includes(file));
  return [...new Set(others.map((file) => path.dirname(insideFolder(found.dir, file, CASE_FILE))))];
}

function effectsCall(target: Target, scratch: string): Call {
  const classes = path.join(scratch, 'classes');
  compile(target, classes, target.processors);
  const out = path.join(scratch, 'effects.json');
  const request = path.join(scratch, 'request.json');
  const module = {
    id: 'case',
    main: [classes],
    classpath: target.found.jars,
    resources: resourceFolders(target),
    output: out,
  };
  writeFileSync(request, JSON.stringify({ modules: [module] }));
  return { args: [...target.proof.engineArgs, 'effects', request], out };
}

export function callFor(target: Target, scratch: string, selection: Selection): Call {
  switch (target.proof.runner) {
    case 'effects':
      return effectsCall(target, scratch);
    case 'command':
    case 'script':
      return selection === PROVEN
        ? ownCall(target, scratch)
        : languageCall(target, scratch, selection);
    case 'engine':
      return languageCall(target, scratch, selection);
  }
}

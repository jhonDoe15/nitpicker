import { execFileSync, spawnSync } from 'node:child_process';
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { fieldOf, listOf, numberOr, parseJson, textOf } from '../../shared/values/readers.mts';
import type { Proof } from './manifest.mts';
import type { Checkout } from './sources.mts';

export type Finding = {
  readonly file: string;
  readonly rule: string;
  readonly line: number;
  readonly column: number;
  readonly message: string;
};

export type Observation = {
  readonly findings: readonly Finding[];
  readonly unread: readonly string[];
};
export type Selection = 'proven' | 'others';

export type Engine = {
  readonly binary: string;
  readonly xpathRules: string;
  readonly root: string;
};

type Call = { readonly args: readonly string[]; readonly out: string; readonly binary?: string };

const UNCOMPARED_GROUPS: readonly string[] = ['custom', 'development', 'group', 'typescript-typed'];
const REPORT_EXIT_STATUSES: readonly number[] = [0, 3];
const MAX_OUTPUT = 256 * 1024 * 1024;

function listedRules(engine: Engine, proof: Proof): string[] {
  const xpath = proof.language === 'java' ? ['--xpath-rules', engine.xpathRules] : [];
  const listed = execFileSync(
    engine.binary,
    ['list-rules', '--language', proof.language, '--json', ...xpath],
    {
      encoding: 'utf8',
      maxBuffer: MAX_OUTPUT,
    },
  );
  return listOf(parseJson(listed))
    .filter((rule) => !UNCOMPARED_GROUPS.includes(textOf(fieldOf(rule, 'group'))))
    .map((rule) => textOf(fieldOf(rule, 'id')))
    .filter((id) => !id.startsWith('_') && !proof.rules.includes(id));
}

function writeList(file: string, lines: readonly string[]): string {
  writeFileSync(file, `${lines.join('\n')}\n`);
  return file;
}

function ownCall(engine: Engine, proof: Proof, found: Checkout, scratch: string): Call {
  const out = path.join(scratch, 'report.json');
  const values: Readonly<Record<string, string>> = {
    '{list}': writeList(path.join(scratch, 'files.txt'), found.every),
    '{out}': out,
    '{dir}': found.dir,
    '{base}': found.base?.dir ?? '',
    '{baseList}': writeList(path.join(scratch, 'base-files.txt'), found.base?.every ?? []),
  };
  const words = proof.command.map((word) => values[word] ?? word);
  if (proof.runner !== 'script') {
    return { args: [...words, ...proof.engineArgs], out };
  }
  const [script = '', ...rest] = words;
  return { binary: process.execPath, args: [path.resolve(engine.root, script), ...rest], out };
}

function ruleArgs(engine: Engine, proof: Proof, selection: Selection): string[] {
  if (selection === 'proven') {
    return ['--rules', proof.rules.join(',')];
  }
  if (proof.language === 'rust') {
    return [];
  }
  const rules = listedRules(engine, proof);
  if (rules.length === 0) {
    throw new Error(`the engine lists no ${proof.language} rule to compare with`);
  }
  return ['--rules', rules.join(',')];
}

function engineCall(
  engine: Engine,
  proof: Proof,
  found: Checkout,
  scratch: string,
  selection: Selection,
): Call {
  if ((proof.runner === 'command' || proof.runner === 'script') && selection === 'proven') {
    return ownCall(engine, proof, found, scratch);
  }
  const out = path.join(scratch, 'report.json');
  const typescript = proof.language === 'typescript';
  const lines = found.files.map((file) =>
    typescript ? `${path.join(found.dir, file)}\t${file}` : file,
  );
  const list = writeList(path.join(scratch, 'files.txt'), lines);
  const command = typescript ? 'typescript-lint' : proof.language;
  const args = [
    command,
    '--files',
    list,
    ...ruleArgs(engine, proof, selection),
    '--out',
    out,
    ...proof.engineArgs,
  ];
  if (proof.language === 'java') {
    args.push('--xpath-rules', engine.xpathRules);
    if (found.jars.length > 0) {
      args.push('--classpath', found.jars.join(path.delimiter));
    }
  }
  return { args, out };
}

function javac(): string {
  const home = process.env['JAVA_HOME'];
  return home === undefined ? 'javac' : path.join(home, 'bin', 'javac');
}

function compile(found: Checkout, classes: string): void {
  mkdirSync(classes, { recursive: true });
  const classpath = found.jars.length > 0 ? ['-classpath', found.jars.join(path.delimiter)] : [];
  execFileSync(
    javac(),
    ['-d', classes, '-proc:none', '-nowarn', '-g', ...classpath, ...found.files],
    {
      cwd: found.dir,
      stdio: ['ignore', 'ignore', 'pipe'],
      maxBuffer: MAX_OUTPUT,
    },
  );
}

function effectsCall(proof: Proof, found: Checkout, scratch: string): Call {
  const classes = path.join(scratch, 'classes');
  compile(found, classes);
  const out = path.join(scratch, 'effects.json');
  const request = path.join(scratch, 'request.json');
  const module = { id: 'case', main: [classes], classpath: found.jars, output: out };
  writeFileSync(request, JSON.stringify({ modules: [module] }));
  return { args: [...proof.engineArgs, 'effects', request], out };
}

function sourceOf(found: Checkout, className: string, fileName: string): string {
  const folder = className.split('.').slice(0, -1).join('/');
  const suffix = folder === '' ? fileName : `${folder}/${fileName}`;
  return found.files.find((file) => file === suffix || file.endsWith(`/${suffix}`)) ?? suffix;
}

function effectsObservation(
  proof: Proof,
  found: Checkout,
  report: unknown,
  selection: Selection,
): Observation {
  const findings = listOf(fieldOf(report, 'violations'))
    .map((row) => ({
      file: sourceOf(found, textOf(fieldOf(row, 'className')), textOf(fieldOf(row, 'fileName'))),
      rule: textOf(fieldOf(row, 'rule')),
      line: numberOr(fieldOf(row, 'line'), 0),
      column: 0,
      message: textOf(fieldOf(row, 'detail') ?? ''),
    }))
    .filter((finding) => proof.rules.includes(finding.rule) === (selection === 'proven'));
  return { findings, unread: unreadOf(report) };
}

function unreadOf(report: unknown): string[] {
  return listOf(fieldOf(report, 'handBacks'))
    .map(
      (handBack) => `${textOf(fieldOf(handBack, 'file'))} (${textOf(fieldOf(handBack, 'reason'))})`,
    )
    .toSorted();
}

function selected(proof: Proof, selection: Selection, seen: Observation): Observation {
  const proven = selection === 'proven';
  return {
    ...seen,
    findings: seen.findings.filter((finding) => proof.rules.includes(finding.rule) === proven),
  };
}

function within(dir: string, file: string): string | undefined {
  const inner = path.relative(dir, path.resolve(dir, file));
  return inner.startsWith('..') || path.isAbsolute(inner) ? undefined : inner.replaceAll('\\', '/');
}

function relative(found: Checkout, file: string): string {
  if (file === '') {
    return file;
  }
  const own = within(found.dir, file);
  if (own !== undefined) {
    return own;
  }
  const based =
    found.base === undefined ? undefined : within(found.base.dir, path.resolve(found.dir, file));
  if (based === undefined) {
    throw new Error(`a finding names a file outside the case: ${file}`);
  }
  return `base/${based}`;
}

function reportObservation(found: Checkout, report: unknown): Observation {
  const findings = listOf(fieldOf(report, 'findings'))
    .map((row) => ({
      file: relative(found, textOf(fieldOf(row, 'file'))),
      rule: textOf(fieldOf(row, 'rule')),
      line: numberOr(fieldOf(row, 'line'), 0),
      column: numberOr(fieldOf(row, 'column'), 0),
      message: textOf(fieldOf(row, 'message')),
    }))
    .filter((finding) => !finding.rule.startsWith('_'));
  return { findings, unread: unreadOf(report) };
}

function withCall<Result>(
  engine: Engine,
  proof: Proof,
  found: Checkout,
  selection: Selection,
  use: (call: Call) => Result,
): Result {
  const scratch = mkdtempSync(path.join(tmpdir(), 'rule-proof-'));
  try {
    const call =
      proof.runner === 'effects'
        ? effectsCall(proof, found, scratch)
        : engineCall(engine, proof, found, scratch, selection);
    return use(call);
  } finally {
    rmSync(scratch, { recursive: true, force: true });
  }
}

export function observe(
  engine: Engine,
  proof: Proof,
  found: Checkout,
  selection: Selection,
): Observation {
  return withCall(engine, proof, found, selection, ({ args, out, binary }) => {
    const run = spawnSync(binary ?? engine.binary, [...args], {
      cwd: found.dir,
      encoding: 'utf8',
      maxBuffer: MAX_OUTPUT,
    });
    if (run.status === null || !REPORT_EXIT_STATUSES.includes(run.status)) {
      throw new Error(
        `the engine failed (${String(run.status)}): ${run.stderr ?? String(run.error)}`,
      );
    }
    const report = parseJson(readFileSync(out, 'utf8'));
    return proof.runner === 'effects'
      ? effectsObservation(proof, found, report, selection)
      : selected(proof, selection, reportObservation(found, report));
  });
}

export function instructions(engine: Engine, proof: Proof, found: Checkout): number {
  if (proof.runner === 'script') {
    throw new Error(`${proof.id}: instructions are counted for the engine only`);
  }
  return withCall(engine, proof, found, 'proven', ({ args }) => {
    const tool = [
      '--tool=callgrind',
      `--callgrind-out-file=${path.join(tmpdir(), 'rule-proof-callgrind.%p')}`,
    ];
    const run = spawnSync(
      process.env['VALGRIND'] ?? 'valgrind',
      [...tool, engine.binary, ...args],
      {
        cwd: found.dir,
        encoding: 'utf8',
        maxBuffer: MAX_OUTPUT,
        env: { ...process.env, RAYON_NUM_THREADS: '1' },
      },
    );
    const collected = /Collected : (\d+)/u.exec(run.stderr ?? '')?.[1];
    if (collected === undefined) {
      throw new Error(`valgrind gave no instruction count: ${run.stderr ?? String(run.error)}`);
    }
    return Number(collected);
  });
}

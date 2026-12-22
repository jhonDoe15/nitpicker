import { chmodSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { applyDisable, describeDisableCascade } from '../../../../core/configuration/config.mts';
import { parseRunnerArguments } from '../../../../core/tooling/runner-arguments.mts';
import { temporaryRootMaker, writeFiles } from '../../../../core/test-support/temporary-roots.mts';
import { configureRunnerAnalyzer } from '../../../../core/tooling/runner-language/configure/configure-runner.mts';
import { createRustAnalyzers } from '../rust-analyzer.mts';
import { analyzeRustSnapshot } from '../rust-runner.mts';
import { metadataJson } from '../test-support/cargo-messages.mts';
import type { FindingRow, ProcessResult, Spawn } from '../rust-types.mts';

const temporaryRoot = temporaryRootMaker('rust-source-only-');

const WIDE_SOURCE = `pub fn wide() -> u64 {\n    ${'1 + '.repeat(40)}1\n}\n`;
const ENGINE_FINDING = {
  file: 'src/lib.rs',
  rule: 'no-unchecked-byte-slice',
  line: 2,
  column: 5,
  message: 'Sliced.',
};
const FAKE_ENGINE = [
  `#!${process.execPath}`,
  "const { writeFileSync } = process.getBuiltinModule('node:fs');",
  "const out = process.argv[process.argv.indexOf('--out') + 1];",
  `const report = ${JSON.stringify({ schemaVersion: 1, findings: [ENGINE_FINDING], handBacks: [] })};`,
  'writeFileSync(out, JSON.stringify(report));',
].join('\n');
const MISSING: ProcessResult = {
  stdout: '',
  stderr: '',
  status: null,
  error: Object.assign(new Error('spawn cargo ENOENT'), { code: 'ENOENT' }),
};
const SOURCE_FINDINGS = [
  'structure/line-length-limit src/lib.rs enforceable',
  'rust-rules/no-unchecked-byte-slice src/lib.rs enforceable',
];
const PARTS = ['rust-tests', 'mutation', 'rust-dependencies'];
const ANALYZER_NAMES = ['rust', ...PARTS];

function project() {
  const root = temporaryRoot();
  writeFiles(root, { 'src/lib.rs': WIDE_SOURCE, 'engine/nitpicker-engine': FAKE_ENGINE });
  const engine = path.join(root, 'engine/nitpicker-engine');
  chmodSync(engine, 0o755);
  const environment = { XDG_CACHE_HOME: path.join(root, '.cache'), NITPICKER_ENGINE: engine };
  return { root, environment };
}

function cargo(outputs: Readonly<Record<string, ProcessResult>>) {
  const calls: string[] = [];
  const spawn: Spawn = (_program, args) => {
    const subcommand = args[0] ?? '';
    calls.push(subcommand);
    return outputs[subcommand] ?? { stdout: '', stderr: '', status: 0 };
  };
  return { spawn, calls };
}

function summary(findings: readonly FindingRow[]): string[] {
  return findings.map(
    ({ tool, rule, path: file, classification }) => `${tool}/${rule} ${file} ${classification}`,
  );
}

describe('a full run that cargo cannot load', () => {
  it('still reports the file limits and the Rust rules, beside the tool error', () => {
    const { root, environment } = project();

    const { findings } = analyzeRustSnapshot({
      projectRoot: root,
      environment,
      spawn: () => MISSING,
    });

    expect(summary(findings)).toEqual([
      ...SOURCE_FINDINGS,
      'rust/cargo-metadata-failed . tool-error',
    ]);
  });

  it('still reports them when the clippy build fails before any diagnostic', () => {
    const { root, environment } = project();
    const { spawn } = cargo({
      metadata: { stdout: metadataJson(root), stderr: '', status: 0 },
      clippy: { stdout: '', stderr: 'error: failed to load manifest', status: 101 },
    });

    const { findings } = analyzeRustSnapshot({ projectRoot: root, environment, spawn });

    expect(summary(findings)).toEqual([
      ...SOURCE_FINDINGS,
      'rust/cargo-clippy-failed . tool-error',
    ]);
  });

  it.each(PARTS)('leaves the %s part only its tool error', (part) => {
    const { root, environment } = project();

    const { findings } = analyzeRustSnapshot({
      projectRoot: root,
      environment,
      spawn: () => MISSING,
      part,
    });

    expect(summary(findings)).toEqual([`${part}/cargo-metadata-failed . tool-error`]);
  });
});

describe('a source-only run', () => {
  it('runs no cargo step, reports the source findings and notes what it skipped', () => {
    const { root, environment } = project();
    const { spawn, calls } = cargo({});

    const { findings } = analyzeRustSnapshot({
      projectRoot: root,
      environment,
      spawn,
      policy: { buildOff: true },
    });

    expect(summary(findings)).toEqual(['rust/build-skipped . descriptive', ...SOURCE_FINDINGS]);
    expect(findings[0]?.message).toBe(
      'Source-only run: "build" is in "disable", so rustc, clippy and rustfmt did not run ' +
        '(they need cargo and a build). Remove "build" from "disable" for a full run before you finish.',
    );
    expect(calls).toEqual([]);
  });

  it.each(PARTS)('leaves only the note in the %s part', (part) => {
    const { root, environment } = project();
    const { spawn, calls } = cargo({});

    const { findings } = analyzeRustSnapshot({
      projectRoot: root,
      environment,
      spawn,
      part,
      policy: { buildOff: true },
    });

    expect(summary(findings)).toEqual([`${part}/build-skipped . descriptive`]);
    expect(calls).toEqual([]);
  });
});

describe('"disable": ["build"] with the rust preset', () => {
  it('keeps every Rust analyzer and says on the console that none of them builds', () => {
    const analyzers = createRustAnalyzers();

    expect(applyDisable(analyzers, { disable: ['build'] }).map(({ name }) => name)).toEqual(
      ANALYZER_NAMES,
    );
    expect(describeDisableCascade(analyzers, { disable: ['build'] })).toEqual(
      ANALYZER_NAMES.map(
        (name) =>
          `build is turned off by "disable", so ${name} does not run it on the base or the head`,
      ),
    );
  });

  it('hands every Rust runner --build off, in the configuration hash', () => {
    const analyzers = createRustAnalyzers();

    const configured = analyzers.map((analyzer) => {
      const off = configureRunnerAnalyzer(analyzer, { buildOff: true });
      const { args } = off.createInvocation({ projectRoot: '/work', toolRoot: '/tool' });
      return [off.configurationHash === analyzer.configurationHash, ...args.slice(-4)];
    });

    expect(configured).toEqual(
      ANALYZER_NAMES.map(() => [false, '--build', 'off', '--snapshot', 'head']),
    );
  });

  it('reads --build off back into the policy and refuses any other value', () => {
    expect(parseRunnerArguments(['--project-root', '.', '--build', 'off']).policy.buildOff).toBe(
      true,
    );
    expect(parseRunnerArguments(['--project-root', '.']).policy.buildOff).toBeUndefined();
    expect(() => parseRunnerArguments(['--project-root', '.', '--build', 'on'])).toThrow(
      new Error('--build must be: off'),
    );
  });
});

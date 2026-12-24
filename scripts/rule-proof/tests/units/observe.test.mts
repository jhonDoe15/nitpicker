import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { temporaryProjectMaker } from '../../../../core/test-support/temporary-roots.mts';
import type { Target } from '../../calls.mts';
import { instructions, observe } from '../../observe.mts';
import type { Checkout } from '../../sources.mts';
import { engineIn, sampleProof, type Shape } from './samples.mts';

const ENGINE = `#!/usr/bin/env node
const fs = require('node:fs');
const args = process.argv.slice(2);
const after = (flag) => args[args.indexOf(flag) + 1];
const out = args.includes('effects')
  ? JSON.parse(fs.readFileSync(args[args.indexOf('effects') + 1], 'utf8')).modules[0].output
  : after('--out');
fs.writeFileSync(out, after('--report'));
process.stderr.write('engine stopped');
process.exitCode = Number(after('--status'));
`;

const VALGRIND = `#!/usr/bin/env node
process.stderr.write(process.argv.includes('--report') ? '==1== Collected : 4321\\n' : 'no counter');
`;

const project = temporaryProjectMaker('rule-proof-observe-');

function target(report: unknown, proof: Shape = {}, status = 0): Target {
  const folder = project({ 'case/A.java': 'class A {}\n', 'base/B.java': 'class B {}\n' });
  const engine = engineIn(folder, {
    engine: ENGINE,
    javac: '#!/bin/sh\n',
    valgrind: VALGRIND,
    environment: process.env,
  });
  const dir = path.join(folder, 'case');
  const files = ['A.java', 'src/p/B.java'];
  const found: Checkout = { dir, files, every: files, jars: [], runtimeJars: [] };
  const own = sampleProof({
    language: 'rust',
    engineArgs: ['--report', JSON.stringify(report), '--status', String(status)],
    ...proof,
  });
  return { engine, proof: own, found, processors: false };
}

function based(change: Target): Target {
  const base = { ...change.found, dir: path.join(change.found.dir, '../base') };
  return { ...change, found: { ...change.found, base } };
}

function row(file: string): Shape {
  return { file, rule: 'bug', line: 1, column: 2, message: 'm' };
}

describe('observing the engine', () => {
  it('names the source of an effects violation by its class and file name', () => {
    const violations = [
      { rule: 'bug', className: 'A', fileName: 'A.java', line: 1 },
      { rule: 'bug', className: 'p.B', fileName: 'B.java', line: 2, detail: 'writes' },
      { rule: 'bug', className: 'q.Gone', fileName: 'Gone.java', line: 3 },
    ];
    const effects = target({ violations }, { language: 'java', runner: 'effects' });

    expect(observe(effects, 'proven', ['A.java'])).toEqual({
      findings: [
        { file: 'A.java', rule: 'bug', line: 1, column: 0, message: '' },
        { file: 'src/p/B.java', rule: 'bug', line: 2, column: 0, message: 'writes' },
        { file: 'q/Gone.java', rule: 'bug', line: 3, column: 0, message: '' },
      ],
      unread: [],
    });
  });

  it.each([
    ['a finding about no file', '', ''],
    ['a file of the base commit', '../base/B.java', 'base/B.java'],
  ])('keeps %s apart from the files of the case', (_name, file, expected) => {
    const run = based(target({ findings: [row(file)] }));

    expect(observe(run, 'proven', ['A.java']).findings).toEqual([row(expected)]);
  });

  it.each([
    ['with no base commit', (run: Target) => run],
    ['with a base commit', based],
  ])('refuses a finding outside the case %s', (_name, change) => {
    const run = change(target({ findings: [row('../elsewhere.java')] }));

    expect(() => observe(run, 'proven', ['A.java'])).toThrow(
      'a finding names a file outside the case: ../elsewhere.java',
    );
  });

  it('fails when the engine does not finish with a report', () => {
    expect(() => observe(target({}, {}, 1), 'proven', ['A.java'])).toThrow(
      'the engine failed (1): engine stopped',
    );
  });
});

describe('counting instructions', () => {
  it('reads the count valgrind collected', () => {
    expect(instructions(target({}))).toBe(4321);
  });

  it('counts for the engine only', () => {
    const script = target({}, { runner: 'script', command: ['probe.mts'] });

    expect(() => instructions(script)).toThrow('r: instructions are counted for the engine only');
  });

  it('fails when valgrind gives no count', () => {
    const silent = target({}, { engineArgs: [] });

    expect(() => instructions(silent)).toThrow('valgrind gave no instruction count: no counter');
  });
});

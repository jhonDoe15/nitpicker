import { chmodSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, afterEach, beforeAll, describe, expect, it, vi } from 'vitest';
import { engineFailureFindings } from '../../engine/notices/engine-notices.mts';
import { collectEngineNotices } from '../../engine/notices/notice-scope.mts';
import {
  binary,
  block,
  call,
  check,
  free,
  functionOf,
  local,
  node,
  NONE,
  num,
} from '../decided/test-support/flow-nodes.mts';
import type { DecidedUnit, RuleContext } from '../decided/typed/decided-types.mts';
import { decidedConditionFindings } from './decided-conditions.mts';

const CONTEXT: RuleContext = { analyzerName: 'structure', isExcepted: () => false };
const count = local('count');

function leaveAbove(limit: string, start: number) {
  return check({ ...binary('>', count, num(limit)), start }, start);
}

const TWICE = functionOf(leaveAbove('5', 2), leaveAbove('7', 3), leaveAbove('7', 4));

function unitAt(file: string, tree = TWICE): DecidedUnit {
  return { id: `${file}#f()`, file, name: 'f()', final: false, tree };
}

let folder: string;

beforeAll(() => {
  folder = mkdtempSync(path.join(tmpdir(), 'nitpicker-conditions-'));
});

afterAll(() => {
  rmSync(folder, { recursive: true, force: true });
});

afterEach(() => {
  vi.unstubAllEnvs();
});

function engineRunning(script: string): void {
  const engine = path.join(mkdtempSync(path.join(folder, 'engine-')), 'engine');
  writeFileSync(engine, `#!/bin/sh\n${script}\n`);
  chmodSync(engine, 0o755);
  vi.stubEnv('NITPICKER_ENGINE', engine);
}

describe('the decided conditions the engine finds', () => {
  it('are findings of their own units, each repeat with its own number', () => {
    const units = [
      unitAt('src/A.java', functionOf()),
      unitAt('src/B.java'),
      unitAt('src/C.java', block(TWICE)),
    ];
    const findings = decidedConditionFindings(units, CONTEXT);
    expect(findings.map(({ identity, location }) => [identity, location?.line])).toEqual([
      ['decided-condition:src/B.java#f():false:count > 7#1', 3],
      ['decided-condition:src/B.java#f():false:count > 7#2', 4],
    ]);
  });

  it('come from a boolean conversion that an earlier guard settles', () => {
    const flag = local('flag');
    const converted = node('declare', { start: 3 }, NONE, local('y'), call(free('bool'), flag));
    const guarded = functionOf(node('if', { start: 2 }, flag, block(converted), NONE));
    const [finding] = decidedConditionFindings([unitAt('app/rules.py', guarded)], CONTEXT);
    expect(finding?.message).toContain('Write the constant (`true` or `false`)');
  });

  it('leave out an excepted file', () => {
    const units = [unitAt('src/A.java'), unitAt('src/B.java')];
    const findings = decidedConditionFindings(units, {
      ...CONTEXT,
      isExcepted: (_, file) => file === 'src/A.java',
    });
    expect(findings.map(({ path: file }) => file)).toEqual(['src/B.java', 'src/B.java']);
  });
});

describe('the decided conditions without an engine', () => {
  it('are none, with a notice that they were not checked', () => {
    vi.stubEnv('NITPICKER_ENGINE', 'off');
    const { value, notices } = collectEngineNotices(() =>
      decidedConditionFindings([unitAt('src/A.java')], CONTEXT),
    );
    expect(value).toEqual([]);
    expect(notices.map(({ step, tool, failed }) => [step, tool, failed])).toEqual([
      ['condition-rules', 'structure', false],
    ]);
  });

  it.each([
    ['nothing to check', [], CONTEXT],
    ['only excepted files', [unitAt('src/A.java')], { ...CONTEXT, isExcepted: () => true }],
    ['no function', [unitAt('src/A.java', block())], CONTEXT],
  ])('need no notice when there is %s', (_, units, context) => {
    vi.stubEnv('NITPICKER_ENGINE', 'off');
    const { value, notices } = collectEngineNotices(() => decidedConditionFindings(units, context));
    expect([value, notices]).toEqual([[], []]);
  });
});

describe.skipIf(process.platform === 'win32')(
  'the decided conditions on an engine that breaks',
  () => {
    const row =
      '{"rule":"decided-condition","unit":0,"line":3,"condition":"a","verdict":"true","part":"value","reason":"b"}';

    it.each([
      ['stops with an error', 'exit 3'],
      ['is killed after some rows', `echo '${row}' > "$5"; kill -9 $$`],
      ['writes half a row', `echo '${row.slice(0, 40)}' > "$5"`],
      ['writes nothing', 'exit 0'],
    ])('are none, with a tool error, when it %s', (_, script) => {
      engineRunning(script);
      const { value, notices } = collectEngineNotices(() =>
        decidedConditionFindings([unitAt('src/A.java')], CONTEXT),
      );
      expect(value).toEqual([]);
      expect(
        engineFailureFindings(notices).map(({ tool, classification }) => [tool, classification]),
      ).toEqual([['structure', 'tool-error']]);
    });

    it('keep the findings of the other units when it crashes on one', () => {
      const crash = '{"rule":"decided-condition","unit":1,"crash":"out of range"}';
      engineRunning(`printf '%s\\n' '${row}' '${crash}' > "$5"`);
      const findings = decidedConditionFindings(
        [unitAt('src/A.java'), unitAt('src/B.java')],
        CONTEXT,
      );
      expect(findings.map(({ rule, path: file }) => [rule, file])).toEqual([
        ['decided-condition', 'src/A.java'],
        ['rule-crashed', 'src/B.java'],
      ]);
      expect(findings[1]?.message).toContain('crashed on `f()` (out of range)');
    });
  },
);

import { existsSync, mkdirSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { useTempProjects } from '../../../../shared/test-support/temp-projects.mts';
import { NO_ENGINE_REASON } from '../../../../shared/engine/notices/engine-notices.mts';
import type { EngineStart } from '../../../../shared/engine/engine-run.mts';
import { classEdgesOnEngine, classEdgesPlanOf } from './class-edges-engine.mts';

const projectWith = useTempProjects('nitpicker-class-edges-engine-');

function setup() {
  const root = projectWith({});
  const binary = path.join(root, 'nitpicker-engine');
  writeFileSync(binary, '');
  const out = path.join(root, 'report', 'jdeps-output.txt');
  mkdirSync(path.dirname(out), { recursive: true });
  writeFileSync(out, 'stale');
  const plan = { out, directories: [path.join(root, 'main'), path.join(root, 'test')] };
  return { plan, environment: { NITPICKER_ENGINE: binary } };
}

const writing: EngineStart = (argumentList) => {
  writeFileSync(
    String(argumentList[argumentList.indexOf('--out') + 1]),
    '   a.A -> b.B   classes\n',
  );
  return { status: 0, stdout: '', stderr: '' };
};

describe('classEdgesOnEngine', () => {
  it('runs java-class-edges with the output file and every class folder', () => {
    const { plan, environment } = setup();
    const calls: (readonly string[])[] = [];
    const run: EngineStart = (argumentList, options) => {
      calls.push(argumentList);
      return writing(argumentList, options);
    };

    expect(classEdgesOnEngine(plan, environment, { run })).toBe(true);
    expect(calls).toEqual([['java-class-edges', '--out', plan.out, ...plan.directories]]);
    expect(existsSync(plan.out)).toBe(true);
  });

  it('leaves the graph to jdeps, and says why, when the engine is off', () => {
    const { plan } = setup();
    const written: string[] = [];

    expect(
      classEdgesOnEngine(
        plan,
        { NITPICKER_ENGINE: 'off' },
        { log: { write: (text) => written.push(text) } },
      ),
    ).toBe(false);
    expect(existsSync(plan.out)).toBe(false);
    expect(written.join('')).toContain(NO_ENGINE_REASON);
  });

  it('leaves the graph to jdeps, and says why, when the engine hands it back or fails', () => {
    const { plan, environment } = setup();
    const written: string[] = [];
    const run: EngineStart = () => ({
      status: 3,
      stdout: '',
      stderr: 'cannot read the class file A.class',
    });

    expect(
      classEdgesOnEngine(plan, environment, { run, log: { write: (text) => written.push(text) } }),
    ).toBe(false);
    expect(existsSync(plan.out)).toBe(false);
    expect(written).toEqual([
      'nitpicker: the engine did not build the class graph, jdeps does: cannot read the class file A.class\n',
    ]);
  });
});

describe('classEdgesOnEngine without engine output', () => {
  it('names the exit status when the engine failed without saying why', () => {
    const { plan, environment } = setup();
    const written: string[] = [];
    const run: EngineStart = () => ({ status: 5, stdout: '', stderr: '  \n' });

    expect(
      classEdgesOnEngine(plan, environment, { run, log: { write: (text) => written.push(text) } }),
    ).toBe(false);
    expect(written).toEqual([
      'nitpicker: the engine did not build the class graph, jdeps does: exit status 5\n',
    ]);
  });
});

describe('classEdgesPlanOf', () => {
  it('reads the output file and the folders', () => {
    expect(classEdgesPlanOf({ out: '/o', directories: ['/a', '/b'] })).toEqual({
      out: '/o',
      directories: ['/a', '/b'],
    });
  });
});

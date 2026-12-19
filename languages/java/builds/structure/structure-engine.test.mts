import { chmodSync, existsSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { useTempProjects } from '../../../../shared/test-support/temp-projects.mts';
import { NO_ENGINE_REASON } from '../../../../shared/engine/notices/engine-notices.mts';
import type { EngineStart } from '../../../../shared/engine/engine-run.mts';
import { STRUCTURE_ENGINE_LOG, structureOnEngine } from './structure-engine.mts';

const projectWith = useTempProjects('nitpicker-structure-engine-');

const STRUCTURE_NOTICE = {
  step: 'structure',
  tool: 'structure',
  label: 'StructureMetrics',
  unchecked: 'The structure metrics (method size, nesting, complexity and the CRAP check)',
};

function setup() {
  const root = projectWith({});
  const binary = path.join(root, 'nitpicker-engine');
  writeFileSync(binary, '');
  const structure = path.join(root, 'structure.json');
  const classes = path.join(root, 'classes.json');
  writeFileSync(structure, 'stale');
  writeFileSync(classes, 'stale');
  return {
    plan: { structure, classes, projectDir: root, roots: ['src/main/java'] },
    environment: { NITPICKER_ENGINE: binary },
    log: path.join(root, STRUCTURE_ENGINE_LOG),
  };
}

function noticeIn({ structure }: { readonly structure: string }): unknown {
  const file = path.join(path.dirname(structure), 'engine-notice-structure.json');
  return existsSync(file) ? JSON.parse(readFileSync(file, 'utf8')) : undefined;
}

const writing: EngineStart = (argumentList) => {
  writeFileSync(String(argumentList[2]), '[]\n');
  writeFileSync(String(argumentList[4]), '{"files":{},"classes":[]}\n');
  return { status: 0, stdout: '', stderr: '' };
};

describe('structureOnEngine', () => {
  it('starts the engine binary itself when no runner is given', () => {
    const { plan, environment, log } = setup();
    writeFileSync(
      environment.NITPICKER_ENGINE,
      '#!/bin/sh\nprintf "[]\\n" > "$3"\nprintf "{}\\n" > "$5"\n',
    );
    chmodSync(environment.NITPICKER_ENGINE, 0o755);
    expect(structureOnEngine(plan, environment)).toBe(true);
    expect(readFileSync(plan.structure, 'utf8')).toBe('[]\n');
    expect(readFileSync(plan.classes, 'utf8')).toBe('{}\n');
    expect(readFileSync(log, 'utf8')).toBe('the engine wrote these reports\n');
  });

  it('lets the engine write both reports and notes that it did', () => {
    const { plan, environment, log } = setup();
    const calls: (readonly string[])[] = [];
    const run: EngineStart = (argumentList, options) => {
      calls.push(argumentList);
      return writing(argumentList, options);
    };
    expect(structureOnEngine(plan, environment, { run })).toBe(true);
    expect(calls).toEqual([
      [
        'java-structure',
        '--structure',
        plan.structure,
        '--classes',
        plan.classes,
        '--project',
        plan.projectDir,
        'src/main/java',
      ],
    ]);
    expect(readFileSync(plan.structure, 'utf8')).toBe('[]\n');
    expect(readFileSync(plan.classes, 'utf8')).toBe('{"files":{},"classes":[]}\n');
    expect(readFileSync(log, 'utf8')).toBe('the engine wrote these reports\n');
  });

  it('leaves the module to StructureMetrics when the engine declines it', () => {
    const { plan, environment, log } = setup();
    const written: string[] = [];
    const run: EngineStart = () => ({
      status: 3,
      stdout: '',
      stderr: 'Broken.java: syntax error\n',
    });
    const accepted = structureOnEngine(plan, environment, {
      run,
      log: { write: (text) => written.push(text) },
    });
    expect(accepted).toBe(false);
    expect(existsSync(plan.structure)).toBe(false);
    expect(existsSync(plan.classes)).toBe(false);
    expect(readFileSync(log, 'utf8')).toBe('StructureMetrics runs: Broken.java: syntax error\n');
    expect(written).toEqual([
      'nitpicker: the engine did not measure the structure, StructureMetrics does: Broken.java: syntax error\n',
    ]);
  });

  it('does not accept an engine that wrote only one report', () => {
    const { plan, environment } = setup();
    const run: EngineStart = (argumentList) => {
      writeFileSync(String(argumentList[2]), '[]\n');
      return { status: 0, stdout: '', stderr: '' };
    };
    expect(structureOnEngine(plan, environment, { run })).toBe(true);
    expect(readFileSync(plan.structure, 'utf8')).toBe('[]');
    expect(noticeIn(plan)).toEqual({
      ...STRUCTURE_NOTICE,
      reason: 'the engine failed: exit status 0',
      failed: true,
    });
  });

  it('writes empty reports and a notice, and runs no StructureMetrics, when the engine is off', () => {
    const { plan } = setup();
    const run: EngineStart = () => {
      throw new Error('not called');
    };
    expect(structureOnEngine(plan, { NITPICKER_ENGINE: 'off' }, { run })).toBe(true);
    expect(readFileSync(plan.classes, 'utf8')).toBe('{"files":{},"classes":[]}');
    expect(noticeIn(plan)).toEqual({
      ...STRUCTURE_NOTICE,
      reason: NO_ENGINE_REASON,
      failed: false,
    });
    expect(structureOnEngine(plan, setup().environment, { run: writing })).toBe(true);
    expect(noticeIn(plan)).toBeUndefined();
  });

  it('does not call the engine when the module has no source roots', () => {
    const { plan, environment } = setup();
    const run: EngineStart = () => {
      throw new Error('not called');
    };
    expect(structureOnEngine({ ...plan, roots: [] }, environment, { run })).toBe(false);
  });
});

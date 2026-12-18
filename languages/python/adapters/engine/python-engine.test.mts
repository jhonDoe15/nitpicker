import { chmodSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, describe, expect, it, vi } from 'vitest';
import {
  pythonContextEnvironment,
  pythonImportScanOnEngine,
  pythonStructureOnEngine,
} from './python-engine.mts';

const directories: string[] = [];

function scratch(): string {
  const created = mkdtempSync(path.join(tmpdir(), 'nitpicker-python-engine-'));
  directories.push(created);
  return created;
}

function fakeBinary(root: string): string {
  const file = path.join(root, 'fake-engine');
  writeFileSync(file, '#!/bin/sh\nexit 0\n');
  chmodSync(file, 0o755);
  return file;
}

afterEach(() => {
  vi.unstubAllEnvs();
  for (const created of directories.splice(0)) {
    rmSync(created, { recursive: true, force: true });
  }
});

describe('pythonStructureOnEngine', () => {
  it('returns false when the structure engine switch is off or no binary exists', () => {
    const root = scratch();
    const request = {
      projectRoot: root,
      listing: path.join(root, 'list.txt'),
      structureOut: path.join(root, 's.json'),
    };

    expect(
      pythonStructureOnEngine({ ...request, environment: { NITPICKER_STRUCTURE_ENGINE: 'off' } }),
    ).toBe(false);
    expect(pythonStructureOnEngine({ ...request, environment: { NITPICKER_ENGINE: 'off' } })).toBe(
      false,
    );
  });

  it('throws when NITPICKER_STRUCTURE_ENGINE=required and the engine is missing or fails', () => {
    const root = scratch();
    const binary = fakeBinary(root);
    const request = {
      projectRoot: root,
      listing: path.join(root, 'list.txt'),
      structureOut: path.join(root, 's.json'),
      classesOut: path.join(root, 'c.json'),
      targetVersion: 'py312',
    };

    expect(() =>
      pythonStructureOnEngine({
        ...request,
        environment: { NITPICKER_ENGINE: 'off', NITPICKER_STRUCTURE_ENGINE: 'required' },
      }),
    ).toThrow('NITPICKER_STRUCTURE_ENGINE=required, but there is no engine binary');

    expect(() =>
      pythonStructureOnEngine({
        ...request,
        environment: { NITPICKER_ENGINE: binary, NITPICKER_STRUCTURE_ENGINE: 'required' },
        run: () => ({ status: 2, stdout: '', stderr: 'bad input' }),
      }),
    ).toThrow('python-structure ended with status 2: bad input');
  });

  it('passes flags and returns true when the engine writes the requested outputs', () => {
    const root = scratch();
    const binary = fakeBinary(root);
    const structureOut = path.join(root, 's.json');
    const classesOut = path.join(root, 'c.json');
    const calls: (readonly string[])[] = [];

    const ok = pythonStructureOnEngine({
      projectRoot: root,
      listing: path.join(root, 'list.txt'),
      structureOut,
      classesOut,
      targetVersion: 'py311',
      environment: { NITPICKER_ENGINE: binary },
      run: (args) => {
        calls.push(args);
        writeFileSync(structureOut, '[]');
        writeFileSync(classesOut, '{}');
        return { status: 0, stdout: '', stderr: '' };
      },
    });

    expect(ok).toBe(true);
    expect(calls).toEqual([
      [
        'python-structure',
        '--project',
        root,
        '--files',
        path.join(root, 'list.txt'),
        '--structure',
        structureOut,
        '--classes',
        classesOut,
        '--target-version',
        'py311',
      ],
    ]);
  });
});

describe('pythonImportScanOnEngine', () => {
  it('returns undefined when off, throws when required and failing, and returns stdout on success', () => {
    const root = scratch();
    const binary = fakeBinary(root);
    const requestFile = path.join(root, 'req.json');

    expect(
      pythonImportScanOnEngine({
        requestFile,
        environment: { NITPICKER_STRUCTURE_ENGINE: 'off' },
      }),
    ).toBeUndefined();

    expect(() =>
      pythonImportScanOnEngine({
        requestFile,
        environment: { NITPICKER_ENGINE: binary, NITPICKER_STRUCTURE_ENGINE: 'required' },
        run: () => ({ status: 1, stdout: '', stderr: 'boom' }),
      }),
    ).toThrow('python-import-scan ended with status 1: boom');

    const calls: (readonly string[])[] = [];
    const output = pythonImportScanOnEngine({
      requestFile,
      targetVersion: 'py312',
      environment: { NITPICKER_ENGINE: binary },
      run: (args) => {
        calls.push(args);
        return { status: 0, stdout: '{"a.py":[]}', stderr: '' };
      },
    });

    expect(output).toBe('{"a.py":[]}');
    expect(calls).toEqual([
      ['python-import-scan', '--request', requestFile, '--target-version', 'py312'],
    ]);
  });
});

describe('pythonContextEnvironment', () => {
  it('inherits process.env engine switches while letting context.env override them', () => {
    vi.stubEnv('NITPICKER_STRUCTURE_ENGINE', 'required');
    vi.stubEnv('NITPICKER_ENGINE', 'off');

    const merged = pythonContextEnvironment({ PYTHONPATH: '/tmp/app' });
    expect(merged['NITPICKER_STRUCTURE_ENGINE']).toBe('required');
    expect(merged['NITPICKER_ENGINE']).toBe('off');
    expect(merged['PYTHONPATH']).toBe('/tmp/app');

    const disabled = pythonContextEnvironment({ NITPICKER_STRUCTURE_ENGINE: 'off' });
    expect(disabled['NITPICKER_STRUCTURE_ENGINE']).toBe('off');
  });
});

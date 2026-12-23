import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { coverageFindings } from './coverage-findings.mts';

let root = '';

beforeEach(() => {
  root = mkdtempSync(path.join(tmpdir(), 'nitpicker-coverage-findings-'));
});

afterEach(() => {
  rmSync(root, { recursive: true, force: true });
});

describe('coverageFindings', () => {
  it('names the structure report that was cut off', () => {
    const file = path.join(root, 'structure.json');
    writeFileSync(file, '[{"file":');
    const context = {
      projectRoot: root,
      reportRoot: root,
      reactorRoot: root,
      kotlin: false,
      quick: true,
      manifest: {},
      module: {},
      sourceRoots: [],
      jacoco: '<report name="app"></report>',
    };

    expect(() => coverageFindings(context, { crapLimit: 9, structureSkipped: false })).toThrow(
      `Could not read the structure report ${file}`,
    );
  });
});

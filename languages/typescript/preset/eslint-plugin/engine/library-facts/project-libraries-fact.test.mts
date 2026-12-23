import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { HEAD_POLICY_ENV } from '../../../../../../shared/head-policy.mts';
import { loggerShapesFact } from './logger-shapes-fact.mts';

let directory = '';

beforeEach(() => {
  directory = mkdtempSync(path.join(tmpdir(), 'nitpicker-libraries-'));
});

afterEach(() => {
  rmSync(directory, { recursive: true, force: true });
});

function policyFile(name: string, logger: readonly string[]): string {
  const file = path.join(directory, name);
  writeFileSync(file, JSON.stringify({ libraries: { validation: [], logger, packages: {} } }));
  return file;
}

describe('fileLibraries', () => {
  it('follows the policy an environment names when a reused process rewrites it', () => {
    const environment = { [HEAD_POLICY_ENV]: policyFile('pino.json', ['pino']) };
    const project = { root: directory, environment };
    const file = path.join(directory, 'service.ts');
    expect(loggerShapesFact(file, project)).toBe('err-field');
    environment[HEAD_POLICY_ENV] = policyFile('none.json', []);
    expect(loggerShapesFact(file, project)).toBe('err-field,caught-value');
  });
});

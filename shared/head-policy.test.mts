import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, describe, expect, it, vi } from 'vitest';
import {
  HEAD_POLICY_ENV,
  headPolicyEnvironment,
  readHeadPolicyFile,
  resolveHeadPolicy,
  withHeadPolicyFile,
} from './head-policy.mts';

const directories: string[] = [];

afterEach(() => {
  vi.restoreAllMocks();
  for (const directory of directories.splice(0)) {
    rmSync(directory, { recursive: true, force: true });
  }
});

function policyFileWith(text: string): string {
  const directory = mkdtempSync(path.join(tmpdir(), 'head-policy-'));
  directories.push(directory);
  const file = path.join(directory, 'policy.json');
  writeFileSync(file, text);
  return file;
}

function parseMessage(text: string): string {
  try {
    JSON.parse(text);
  } catch (error) {
    return error instanceof Error ? error.message : '';
  }
  return '';
}

describe('resolving the head policy', () => {
  it('fills the list and map settings and keeps no optional setting of an empty config', () => {
    expect(resolveHeadPolicy()).toStrictEqual({
      exclude: [],
      layout: {},
      exceptions: [],
      thresholds: {},
    });
    expect(resolveHeadPolicy({})).toStrictEqual({
      exclude: [],
      layout: {},
      exceptions: [],
      thresholds: {},
    });
  });

  it('keeps the settings the config sets and the javascript preset only', () => {
    const config = {
      exclude: ['dist'],
      layout: { sharedRoots: ['**/shared'] },
      thresholds: { fileLines: 100 },
      react: { components: 'function' },
      duplicates: { skippedFolders: ['gen'] },
      preset: 'javascript',
    };

    expect(resolveHeadPolicy(config)).toStrictEqual({
      exclude: ['dist'],
      layout: { sharedRoots: ['**/shared'] },
      exceptions: [],
      thresholds: { fileLines: 100 },
      preset: 'javascript',
      react: { components: 'function' },
      duplicates: { skippedFolders: ['gen'] },
    });
    expect(resolveHeadPolicy({ preset: 'python' })).toStrictEqual(resolveHeadPolicy());
  });
});

describe('reading the head policy file', () => {
  it('reads nothing when the environment names no file', () => {
    expect(readHeadPolicyFile({})).toEqual({});
    expect(readHeadPolicyFile({ [HEAD_POLICY_ENV]: '' })).toEqual({});
  });

  it('reads the object the file holds', () => {
    const file = policyFileWith('{"exclude":["dist"]}\n');

    expect(readHeadPolicyFile(headPolicyEnvironment(file))).toEqual({ exclude: ['dist'] });
  });

  it('reads the file again after its text changed', () => {
    const file = policyFileWith('{"exclude":["one"]}');
    const environment = headPolicyEnvironment(file);
    const first = readHeadPolicyFile(environment);
    writeFileSync(file, '{"exclude":["two"]}');

    expect(first).toEqual({ exclude: ['one'] });
    expect(readHeadPolicyFile(environment)).toEqual({ exclude: ['two'] });
  });

  it('reads back the policy a caller wrote for an operation', () => {
    expect(
      withHeadPolicyFile({ exclude: ['x'] }, (file) =>
        readHeadPolicyFile(headPolicyEnvironment(file)),
      ),
    ).toEqual({ exclude: ['x'] });
  });

  it('names the file and the problem when the text is not JSON', () => {
    const file = policyFileWith('{');

    expect(() => readHeadPolicyFile(headPolicyEnvironment(file))).toThrow(
      `${HEAD_POLICY_ENV} file ${file} is not valid JSON: ${parseMessage('{')}`,
    );
  });

  it('names a thrown value that is not an error', () => {
    const file = policyFileWith('{}');
    const thrown: unknown = 'unreadable';
    vi.spyOn(JSON, 'parse').mockImplementation(() => {
      throw thrown;
    });

    expect(() => readHeadPolicyFile(headPolicyEnvironment(file))).toThrow(
      `${HEAD_POLICY_ENV} file ${file} is not valid JSON: unreadable`,
    );
  });

  it.each(['[]', '3', 'null'])('refuses the text %s, which is not an object', (text) => {
    const file = policyFileWith(text);

    expect(() => readHeadPolicyFile(headPolicyEnvironment(file))).toThrow(
      new TypeError(`${HEAD_POLICY_ENV} file ${file} must contain a JSON object`),
    );
  });
});

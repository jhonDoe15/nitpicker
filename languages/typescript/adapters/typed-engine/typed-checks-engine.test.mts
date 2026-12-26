import { chmodSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
import { HEAD_POLICY_ENV } from '../../../../shared/head-policy.mts';
import { TYPED_SERVER_VARIABLE } from '../../../../shared/engine/typed-server/typed-server.mts';
import { runTypedChecks } from './typed-checks.mts';

const STUB = `#!${process.execPath}
const fs = require('node:fs');
const path = require('node:path');
const behavior = JSON.parse(fs.readFileSync(path.join(__dirname, 'behavior.json'), 'utf8'));
const args = process.argv.slice(2);
fs.writeFileSync(path.join(__dirname, 'args.json'), JSON.stringify(args));
if (behavior.out !== undefined) {
  fs.writeFileSync(args[args.indexOf('--out') + 1], behavior.out);
}
process.stderr.write(behavior.stderr ?? '');
process.exit(behavior.status ?? 0);
`;

const folder = mkdtempSync(path.join(tmpdir(), 'nitpicker-typed-engine-'));
const stub = path.join(folder, 'nitpicker-engine');
writeFileSync(stub, STUB);
chmodSync(stub, 0o755);

const apiRoot = path.join(folder, 'api');
const compiler = path.join(
  apiRoot,
  'node_modules',
  `@typescript/typescript-${process.platform}-${process.arch}`,
  'lib',
  process.platform === 'win32' ? 'tsc.exe' : 'tsc',
);
mkdirSync(path.dirname(compiler), { recursive: true });
writeFileSync(path.join(apiRoot, 'package.json'), '{}');
writeFileSync(compiler, '');

afterAll(() => {
  rmSync(folder, { recursive: true, force: true });
});

function engine(behavior: { status?: number; stderr?: string; out?: string }): void {
  writeFileSync(path.join(folder, 'behavior.json'), JSON.stringify(behavior));
}

function argumentsOfLastCall(): string[] {
  const parsed: unknown = JSON.parse(readFileSync(path.join(folder, 'args.json'), 'utf8'));
  return Array.isArray(parsed) ? parsed.map(String) : [];
}

function run(
  extra: Record<string, string> = {},
  project: string | ((folder: string) => string) = 'p.json',
) {
  return runTypedChecks({
    project,
    checks: ['one'],
    inputs: { one: { value: 1 } },
    environment: { NITPICKER_ENGINE: stub, TSRS_BINARY: path.join(folder, 'no-tsrs'), ...extra },
    compilerRoots: { apiRoot },
  });
}

const ANSWER = JSON.stringify({ checks: { one: 'answered' } });

describe('typed checks through the engine', () => {
  it('returns the checks and the report the engine wrote', () => {
    engine({ out: ANSWER });

    expect(run()).toEqual({ checks: { one: 'answered' }, report: { checks: { one: 'answered' } } });
    expect(argumentsOfLastCall().slice(0, 5)).toEqual([
      'typescript-typed',
      '--compiler',
      compiler,
      '--project',
      'p.json',
    ]);
    expect(argumentsOfLastCall().includes('--server')).toBe(false);
  });

  it('asks a project written by a function for its config path', () => {
    engine({ out: ANSWER });
    run({}, (directory) => path.join(directory, 'tsconfig.json'));

    expect(argumentsOfLastCall()[4]?.endsWith('tsconfig.json')).toBe(true);
  });

  it.each(['', 'off'])('does not use a shared server set to %j', (address) => {
    engine({ out: ANSWER });
    run({ [TYPED_SERVER_VARIABLE]: address });

    expect(argumentsOfLastCall().includes('--server')).toBe(false);
  });

  it('hands the shared server address to the engine', () => {
    engine({ out: ANSWER });
    run({ [TYPED_SERVER_VARIABLE]: '/tmp/server.sock' });

    expect(argumentsOfLastCall().slice(-2)).toEqual(['--server', '/tmp/server.sock']);
  });

  it('reports the last line of the engine message when types are unavailable', () => {
    engine({ status: 3, stderr: 'first\nno types here\n' });

    expect(run()).toEqual({ unavailable: 'no types here' });
  });

  it('says when the engine wrote no results, also when the report is not JSON', () => {
    engine({});
    expect(run()).toEqual({ failed: true, unavailable: 'the engine wrote no results' });
    engine({ out: '{' });
    expect(run()).toEqual({ failed: true, unavailable: 'the engine wrote no results' });
  });

  it('says how the engine ended when it fails', () => {
    engine({ status: 2, stderr: ' unknown check \n' });

    expect(run()).toEqual({
      failed: true,
      unavailable: 'the engine ended with status 2: unknown check',
    });
  });

  it('fails a required run whose engine fails', () => {
    engine({ status: 2, stderr: 'unknown check' });

    expect(() => run({ NITPICKER_TYPED_ENGINE: 'required' })).toThrow(
      'NITPICKER_TYPED_ENGINE=required, but the engine ended with status 2: unknown check',
    );
  });

  it('asks tsrs when no compiler is named and tsrs is installed', () => {
    const tsrs = path.join(folder, 'tsrs');
    writeFileSync(tsrs, '#!/bin/sh\nexit 0\n');
    chmodSync(tsrs, 0o755);
    engine({ out: ANSWER });

    expect(run({ TSRS_BINARY: tsrs })).toEqual({
      checks: { one: 'answered' },
      report: { checks: { one: 'answered' } },
    });
    expect(argumentsOfLastCall()).toContain(tsrs);
  });

  it('answers nothing, naming the missing TypeScript 7 compiler, when no tsrs is asked for', () => {
    const outcome = runTypedChecks({
      project: 'p.json',
      checks: ['one'],
      environment: { NITPICKER_ENGINE: stub, TSRS_BINARY: path.join(folder, 'no-tsrs') },
      compilerRoots: { apiRoot: path.join(folder, 'no-api') },
    });

    expect(outcome).toEqual({ unavailable: 'no TypeScript 7 compiler' });
  });

  it('names the missing tsrs compiler when the policy asks for tsrs', () => {
    const policy = path.join(folder, 'tsrs-policy.json');
    writeFileSync(policy, JSON.stringify({ tools: { typescript: { compiler: 'tsrs' } } }));
    const environment = {
      NITPICKER_TYPED_ENGINE: 'required',
      TSRS_BINARY: path.join(folder, 'missing-tsrs'),
      [HEAD_POLICY_ENV]: policy,
    };

    expect(() => run(environment)).toThrow(
      'NITPICKER_TYPED_ENGINE=required, but there is no tsrs compiler',
    );
  });
});

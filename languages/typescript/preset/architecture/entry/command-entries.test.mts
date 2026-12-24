import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { fieldOf } from '../../../../../shared/values/readers.mts';
import { boundaryExitCode } from '../runtime-dependency-boundaries.mts';

const CONTRACTS = fileURLToPath(new URL('../public-contract-usage.mts', import.meta.url));
const BOUNDARIES = fileURLToPath(new URL('../runtime-dependency-boundaries.mts', import.meta.url));
const argv = process.argv;
const exitCode = process.exitCode;
const cwd = process.cwd();
const roots: string[] = [];

afterEach(() => {
  process.argv = argv;
  process.exitCode = exitCode;
  process.chdir(cwd);
  vi.restoreAllMocks();
  for (const root of roots.splice(0)) {
    rmSync(root, { recursive: true, force: true });
  }
});

function project(files: Readonly<Record<string, string>>): string {
  const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-command-entry-'));
  roots.push(root);
  for (const [name, text] of Object.entries(files)) {
    mkdirSync(path.dirname(path.join(root, name)), { recursive: true });
    writeFileSync(path.join(root, name), text);
  }
  return root;
}

async function run(script: string, args: readonly string[]) {
  const output = { out: '', err: '' };
  vi.spyOn(process.stdout, 'write').mockImplementation((chunk: unknown) => {
    output.out += String(chunk);
    return true;
  });
  vi.spyOn(process.stderr, 'write').mockImplementation((chunk: unknown) => {
    output.err += String(chunk);
    return true;
  });
  process.argv = [process.execPath, script, ...args];
  vi.resetModules();
  await import(script);
  return output;
}

describe('the public contract usage command', () => {
  it('prints the findings of the project its tsconfig names', async () => {
    const root = project({
      'tsconfig.json': '{ "compilerOptions": { "noEmit": true }, "files": ["port.ts"] }',
      'port.ts':
        'export interface Port { run(): void; }\nexport class Adapter implements Port { run() {} }\n',
    });

    const output = await run(CONTRACTS, [path.join(root, 'tsconfig.json')]);

    expect(JSON.parse(output.out)).toEqual({
      findings: [{ file: 'port.ts', contract: 'Port', method: 'run' }],
    });
  });

  it('asks for a tsconfig when none is named', async () => {
    await expect(run(CONTRACTS, [])).rejects.toThrow(
      'Usage: public-contract-usage.mjs <tsconfig.json>',
    );
  });
});

describe('the runtime boundary command', () => {
  it.each([
    ['a named folder', (root: string) => [root]],
    ['the default source root when no folder is named', () => []],
  ])('analyzes %s and exits 0 without findings', async (_name, args) => {
    const root = project({ 'decisions/release-policy.ts': 'process.exit(1);\n' });
    process.chdir(project({}));

    const output = await run(BOUNDARIES, args(root));

    const report: unknown = JSON.parse(output.out);

    expect([fieldOf(fieldOf(report, 'summary'), 'findings'), process.exitCode]).toEqual([0, 0]);
  });

  it.each([
    [0, 0],
    [2, 1],
  ])('turns %i findings into exit code %i', (findings, code) => {
    expect(boundaryExitCode(Array.from({ length: findings }))).toBe(code);
  });
});

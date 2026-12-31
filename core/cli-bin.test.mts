import { execFileSync, spawnSync } from 'node:child_process';
import { cpSync, mkdtempSync, readdirSync, readFileSync, rmSync, symlinkSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { projectUsageText } from './command/information/printed-information.mts';
import { checkoutModulePath } from '../shared/paths/checkout-module.mts';
import { fieldAt } from '../scripts/json/fields.mts';
import { parseJson, textOf } from '../shared/values/readers.mts';
import { loadLanguages, DEFAULT_PRESET } from './languages/language-table.mts';

await loadLanguages([DEFAULT_PRESET]);
const temporaryRoots: string[] = [];
const binEntry = checkoutModulePath(path.join(import.meta.dirname, 'bin.mjs'));
const manifest = parseJson(readFileSync(path.join(import.meta.dirname, '../package.json'), 'utf8'));
const PACKAGE_ROOT = path.resolve(import.meta.dirname, '..');
const SHIPPED = ['core', 'shared', 'languages', 'package.json', 'CHANGELOG.md'];
const NOT_SHIPPED = /[\\/](?:node_modules|fixtures)(?:[\\/]|$)/u;

afterEach(() => {
  for (const root of temporaryRoots.splice(0)) rmSync(root, { recursive: true, force: true });
});

function fakedNodeVersion(version: string): string {
  const script = `Object.defineProperty(process.versions, 'node', { value: ${JSON.stringify(version)} });`;
  return imported(script);
}

function imported(script: string): string {
  return `--import=data:text/javascript,${encodeURIComponent(script)}`;
}

describe('nitpicker bin', () => {
  it('is the bin entry of the package', () => {
    expect(fieldAt(manifest, 'bin', 'nitpicker')).toBe('core/bin.mjs');
  });

  it('runs through its shebang when launched as a symlinked bin', () => {
    const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-cli-bin-'));
    temporaryRoots.push(root);
    const binPath = path.join(root, 'nitpicker');
    symlinkSync(binEntry, binPath);

    const stdout = execFileSync(binPath, ['--help'], {
      encoding: 'utf8',
      timeout: 30_000,
      env: {
        ...process.env,
        PATH: [path.dirname(process.execPath), process.env['PATH']].join(path.delimiter),
      },
    });

    expect(stdout).toBe(projectUsageText());
  });

  it('keeps its compiled modules in the folder its child processes use', () => {
    const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-compiled-'));
    temporaryRoots.push(root);
    const { NODE_COMPILE_CACHE: _own, ...environment } = process.env;

    execFileSync(process.execPath, [binEntry, '--help'], {
      timeout: 30_000,
      env: { ...environment, TMPDIR: root, TEMP: root, TMP: root },
    });

    expect(readdirSync(path.join(root, 'nitpicker-node-compile-cache'))).toHaveLength(1);
  });

  it('names the required Node.js version and exits 2 on an older Node.js', () => {
    const withoutNewerApi = imported(
      "import module from 'node:module'; delete module.enableCompileCache;",
    );
    const result = spawnSync(
      process.execPath,
      [fakedNodeVersion('20.18.0'), withoutNewerApi, binEntry, '--help'],
      { encoding: 'utf8', timeout: 30_000 },
    );

    expect({ status: result.status, stdout: result.stdout, stderr: result.stderr }).toEqual({
      status: 2,
      stdout: '',
      stderr:
        'nitpicker needs Node.js 22.14 or newer, and this is Node.js 20.18.0. Install a newer Node.js (for example with nvm install 22).\n',
    });
  });

  it('runs the CLI on the minimum Node.js version', () => {
    const result = spawnSync(process.execPath, [fakedNodeVersion('22.14.0'), binEntry, '--help'], {
      encoding: 'utf8',
      timeout: 30_000,
    });

    expect({ status: result.status, stdout: result.stdout }).toEqual({
      status: 0,
      stdout: projectUsageText(),
    });
  });

  it('prints a changelog entry from a checkout without installed packages', () => {
    const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-no-packages-'));
    temporaryRoots.push(root);
    for (const entry of SHIPPED) {
      cpSync(path.join(PACKAGE_ROOT, entry), path.join(root, entry), {
        recursive: true,
        filter: (source) => !NOT_SHIPPED.test(source),
      });
    }
    const version = textOf(
      fieldAt(parseJson(readFileSync(path.join(root, 'package.json'), 'utf8')), 'version'),
    );

    const result = spawnSync(
      process.execPath,
      [checkoutModulePath(path.join(root, 'core/cli.mjs')), 'changelog', version],
      {
        encoding: 'utf8',
        env: { ...process.env, NODE_PATH: '' },
        timeout: 60_000,
      },
    );

    expect({ status: result.status, stderr: result.stderr }).toEqual({ status: 0, stderr: '' });
  });
});

type Entry = { readonly script: string; readonly load: () => Promise<unknown> };

const BIN: Entry = { script: process.execPath, load: () => import('./bin.mts') };

async function launched(
  commandArguments: readonly string[],
  { script, load }: Entry = BIN,
): Promise<string> {
  const chunks: string[] = [];
  const argv = process.argv;
  const exitCode = process.exitCode;
  const spies = [process.stdout, process.stderr].map((stream) =>
    vi.spyOn(stream, 'write').mockImplementation((chunk) => {
      chunks.push(String(chunk));
      return true;
    }),
  );
  process.argv = [process.execPath, script, ...commandArguments];
  try {
    vi.resetModules();
    await load();
    return chunks.join('');
  } finally {
    process.argv = argv;
    process.exitCode = exitCode;
    for (const spy of spies) {
      spy.mockRestore();
    }
  }
}

describe('the command line module in process', () => {
  it('runs when it is the script that was started', async () => {
    const script = path.join(import.meta.dirname, 'cli.mts');

    await expect(launched(['--help'], { script, load: () => import('./cli.mts') })).resolves.toBe(
      projectUsageText(),
    );
  });
});

describe('the bin in process', () => {
  it('hands a check command to the checks and any other to the command line', async () => {
    const [check, usage] = [await launched(['hygiene', '--help']), await launched(['--help'])];

    expect([check.startsWith('Hygiene check failed: Invalid hygiene argument'), usage]).toEqual([
      true,
      projectUsageText(),
    ]);
  });
});

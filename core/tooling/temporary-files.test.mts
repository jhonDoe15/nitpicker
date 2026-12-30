import { linkPolicyFile, lstatIfExists, removeOwnedLink } from './policy-links.mts';
import {
  inTemporaryFolder,
  removeTrackedTemporaryPaths,
  trackCleanup,
  trackTemporaryPath,
  untrackTemporaryPath,
} from './temporary-files.mts';
import { spawnSync, type SpawnSyncReturns } from 'node:child_process';
import {
  existsSync,
  lstatSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  symlinkSync,
  writeFileSync,
} from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, beforeAll, describe, expect, it, vi } from 'vitest';
import { checkoutModuleUrl } from '../../shared/paths/checkout-module.mts';

const moduleUrl = checkoutModuleUrl(new URL('./temporary-files.mjs', import.meta.url)).href;
const temporaryRoots: string[] = [];

type Scenario = { result: SpawnSyncReturns<string>; target: string };
type Scenarios = Record<
  'failed' | 'terminated' | 'interrupted' | 'cleanedUp' | 'stoppedCleanup' | 'untracked',
  Scenario
>;

afterAll(() => {
  for (const root of temporaryRoots.splice(0)) {
    rmSync(root, { recursive: true, force: true });
  }
});

function runScenario(body: string): Scenario {
  const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-temporary-files-'));
  temporaryRoots.push(root);
  const target = path.join(root, '.nitpicker-test.json');
  const script = [
    `import { writeFileSync } from 'node:fs';`,
    `import { trackCleanup, trackTemporaryPath, untrackTemporaryPath } from ${JSON.stringify(moduleUrl)};`,
    `const target = ${JSON.stringify(target)};`,
    'trackTemporaryPath(target);',
    `writeFileSync(target, '{}');`,
    body,
  ].join('\n');
  const scriptPath = path.join(root, 'scenario.mjs');
  writeFileSync(scriptPath, script);
  const result = spawnSync(process.execPath, [scriptPath], { encoding: 'utf8', timeout: 20_000 });
  return { result, target };
}

describe('a temporary folder', () => {
  it('is there for the work and gone after it, also when the work fails', async () => {
    const folders: string[] = [];
    const work = (folder: string) => {
      folders.push(folder);
      writeFileSync(path.join(folder, 'answer.json'), '{}');
      return Promise.resolve(existsSync(folder));
    };
    await expect(inTemporaryFolder('nitpicker-work-', work)).resolves.toBe(true);
    await expect(
      inTemporaryFolder('nitpicker-work-', async (folder) => {
        await work(folder);
        throw new Error('no answer');
      }),
    ).rejects.toThrow('no answer');
    expect(folders).toHaveLength(2);
    expect(folders.filter((folder) => existsSync(folder))).toEqual([]);
  });
});

describe('tracked temporary files', () => {
  it('removes tracked files when the process fails with an uncaught error', () => {
    const { result, target } = scenarios.failed;
    expect(result.status).not.toBe(0);
    expect(existsSync(target)).toBe(false);
  });

  it('removes tracked files when the process is terminated by SIGTERM', () => {
    const { result, target } = scenarios.terminated;
    expect(result.status).toBe(143);
    expect(existsSync(target)).toBe(false);
  });

  it('removes tracked files when the process is interrupted by SIGINT', () => {
    const { result, target } = scenarios.interrupted;
    expect(result.status).toBe(130);
    expect(existsSync(target)).toBe(false);
  });

  it('runs a tracked cleanup when the process is terminated by SIGTERM', () => {
    const { result, target } = scenarios.cleanedUp;
    expect(result.status).toBe(143);
    expect(existsSync(`${target}.cleaned`)).toBe(true);
  });

  it('does not run a cleanup that was stopped', () => {
    const { result, target } = scenarios.stoppedCleanup;
    expect(result.status).toBe(0);
    expect(existsSync(`${target}.cleaned`)).toBe(false);
  });

  it('keeps files that were untracked', () => {
    const { result, target } = scenarios.untracked;
    expect(result.status).toBe(0);
    expect(existsSync(target)).toBe(true);
  });
});

let scenarios: Scenarios;
beforeAll(() => {
  const cleanup = `trackCleanup(() => writeFileSync(target + '.cleaned', 'done'))`;
  scenarios = {
    failed: runScenario(`throw new Error('boom');`),
    terminated: runScenario(`process.kill(process.pid, 'SIGTERM'); setTimeout(() => {}, 10_000);`),
    interrupted: runScenario(`process.kill(process.pid, 'SIGINT'); setTimeout(() => {}, 10_000);`),
    untracked: runScenario('untrackTemporaryPath(target);'),
    cleanedUp: runScenario(
      `${cleanup}; process.kill(process.pid, 'SIGTERM'); setTimeout(() => {}, 10_000);`,
    ),
    stoppedCleanup: runScenario(`${cleanup}();`),
  };
});

it('untracks a registered temporary path in the running process', () => {
  const target = scenarios.untracked.target;
  trackTemporaryPath(target);
  untrackTemporaryPath(target);
  expect(existsSync(target)).toBe(true);
});

it('removes tracked files and runs tracked cleanups in the running process', () => {
  const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-temporary-files-'));
  temporaryRoots.push(root);
  const target = path.join(root, 'tracked.json');
  const cleaned: string[] = [];
  writeFileSync(target, '{}');
  trackTemporaryPath(target);
  trackCleanup(() => cleaned.push('done'));

  removeTrackedTemporaryPaths();

  expect(existsSync(target)).toBe(false);
  expect(cleaned).toEqual(['done']);
});

describe('signal handlers', () => {
  async function installedHandlers() {
    vi.resetModules();
    const handlers = new Map<string, () => void>();
    const on = vi.spyOn(process, 'on').mockImplementation((event, listener) => {
      handlers.set(String(event), () => {
        listener();
      });
      return process;
    });
    const fresh: typeof import('./temporary-files.mts') = await import('./temporary-files.mts');
    fresh.trackTemporaryPath('/nitpicker-not-there');
    on.mockRestore();
    return handlers;
  }

  it.each([
    ['SIGINT', 130],
    ['SIGTERM', 143],
    ['SIGHUP', 129],
  ])('exits with the signal code on %s when no other listener is left', async (signal, code) => {
    const handlers = await installedHandlers();
    const exit = vi.spyOn(process, 'exit').mockImplementation(vi.fn<() => never>());
    vi.spyOn(process, 'listenerCount').mockReturnValue(1);

    handlers.get(signal)?.();

    expect(exit.mock.calls).toEqual([[code]]);
    vi.restoreAllMocks();
  });

  it('leaves the exit and the cleanup to another listener of the signal', async () => {
    const handlers = await installedHandlers();
    const exit = vi.spyOn(process, 'exit').mockImplementation(vi.fn<() => never>());
    vi.spyOn(process, 'listenerCount').mockReturnValue(2);

    handlers.get('SIGTERM')?.();

    expect(exit.mock.calls).toEqual([]);
    vi.restoreAllMocks();
  });
});

describe('policy links', () => {
  function policyRoot() {
    const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-policy-links-'));
    temporaryRoots.push(root);
    writeFileSync(path.join(root, 'source.json'), '{"a":1}');
    return root;
  }

  it('links a policy file and removes the link', () => {
    const root = policyRoot();
    const linked = linkPolicyFile(path.join(root, 'source.json'), path.join(root, 'target.json'));

    expect(lstatSync(linked.targetPath).isSymbolicLink()).toBe(true);
    expect(readFileSync(linked.targetPath, 'utf8')).toBe('{"a":1}');
    linked.remove();
    expect(existsSync(linked.targetPath)).toBe(false);
  });

  it('writes a transformed copy that is removed with the link', () => {
    const root = policyRoot();
    const linked = linkPolicyFile(
      path.join(root, 'source.json'),
      path.join(root, 'target.json'),
      (text, target) => `${text}|${path.basename(target)}`,
    );

    expect(readFileSync(linked.targetPath, 'utf8')).toBe('{"a":1}|target.json');
    linked.remove();
    expect(existsSync(linked.targetPath)).toBe(false);
  });

  it('refuses a target that already exists', () => {
    const root = policyRoot();
    const target = path.join(root, 'source.json');

    expect(() => linkPolicyFile(path.join(root, 'source.json'), target)).toThrow(
      `Temporary policy target already exists: ${target}`,
    );
  });

  it('refuses to remove a link that was replaced or is gone', () => {
    const root = policyRoot();
    const source = path.join(root, 'source.json');
    const link = path.join(root, 'link.json');
    symlinkSync(source, link, 'file');

    expect(() => {
      removeOwnedLink(link, path.join(root, 'other.json'), 'policy');
    }).toThrow(`Refusing to remove replaced policy link: ${link}`);
    expect(() => {
      removeOwnedLink(source, source, 'policy');
    }).toThrow(`Refusing to remove replaced policy link: ${source}`);
    expect(() => {
      removeOwnedLink(path.join(root, 'gone'), source, 'policy');
    }).toThrow(`Refusing to remove replaced policy link: ${path.join(root, 'gone')}`);
    removeOwnedLink(link, source, 'policy');
    expect(existsSync(link)).toBe(false);
  });

  it('rethrows a stat error that is not a missing file', () => {
    const root = policyRoot();
    const blocked = path.join(root, 'source.json', 'inside');

    expect(() => lstatIfExists(blocked)).toThrow(`ENOTDIR: not a directory, lstat '${blocked}'`);
    expect(lstatIfExists(path.join(root, 'gone'))).toBe(undefined);
  });
});

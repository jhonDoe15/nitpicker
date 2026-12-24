import { readFileSync } from 'node:fs';
import path from 'node:path';
import { pathToFileURL } from 'node:url';
import { describe, expect, it, vi } from 'vitest';
import { temporaryRootMaker } from '../../../core/test-support/temporary-roots.mts';
import { refreshSnapshots } from './snapshots.mjs';

const temporaryRoot = temporaryRootMaker('refresh-snapshots-');

function context({
  installed = '1.0.0',
  committed,
}: { readonly installed?: string | undefined; readonly committed?: string | undefined } = {}) {
  const root = temporaryRoot();
  const file = (name: string) => pathToFileURL(path.join(root, name));
  const write = vi.fn<(text: string) => void>();
  const ruffAsked: string[] = [];
  const reference = {
    installedRuffRules: (ruff: string) => {
      ruffAsked.push(ruff);
      return ruff === 'missing' ? undefined : { version: installed };
    },
    isOlderVersion: (left: string, right: string) => left < right,
    withSelectedNewerRules: (snapshot: unknown) => snapshot,
    readRuffSnapshot: () => ({ version: committed }),
    formattedText: (_root: string, name: string, text: string) =>
      Promise.resolve(`${name} ${text}`),
    RUFF_RULES_FILE: file('ruff.json'),
    TOOL_TEXT_TOOLS: ['pmd'],
    liveToolText: (tool: string) => ({ tool }),
    toolTextFile: (tool: string) => file(`${tool}.json`),
  };
  const read = (name: string) => readFileSync(path.join(root, name), 'utf8');
  return { read, write, ruffAsked, context: { root, reference, stderr: { write } } };
}

describe('refreshing the tool snapshots', () => {
  it('does nothing without a refresh option', async () => {
    const run = context();

    await refreshSnapshots(['--check'], run.context);

    expect(run.ruffAsked).toEqual([]);
  });

  it('writes the ruff and JVM snapshots that are asked for', async () => {
    const run = context();

    await refreshSnapshots(['--refresh-ruff', '--refresh-jvm'], run.context);

    expect(run.ruffAsked).toEqual(['ruff']);
    expect(run.read('ruff.json')).toBe('ruff.json {"version":"1.0.0"}');
    expect(run.read('pmd.json')).toBe('pmd.json {"tool":"pmd"}');
    expect(run.write).not.toHaveBeenCalled();
  });

  it('warns when the named ruff is older than the committed snapshot', async () => {
    const run = context({ committed: '2.0.0' });

    await refreshSnapshots(['--refresh-ruff=/opt/ruff'], run.context);

    expect(run.ruffAsked).toEqual(['/opt/ruff']);
    expect(run.write).toHaveBeenCalledExactlyOnceWith(
      expect.stringContaining('ruff 1.0.0 is older than ruff 2.0.0'),
    );
  });

  it('accepts a ruff as new as the committed snapshot', async () => {
    const run = context({ committed: '1.0.0' });

    await refreshSnapshots(['--refresh-ruff'], run.context);

    expect(run.write).not.toHaveBeenCalled();
  });

  it('fails when ruff cannot be run', async () => {
    const run = context();

    await expect(refreshSnapshots(['--refresh-ruff=missing'], run.context)).rejects.toThrow(
      'ruff could not be run as missing',
    );
  });
});

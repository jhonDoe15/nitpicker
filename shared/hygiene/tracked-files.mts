import { execFileSync } from 'node:child_process';
import { GIT_TIMEOUT_MS } from '../processes/deadlines.mts';

const MAX_LISTING_BYTES = 256 * 1024 * 1024;
const REGULAR_FILE_MODES = new Set(['100644', '100755']);

export function git(root: string, gitArguments: readonly string[], input?: string): string {
  return execFileSync('git', gitArguments, {
    cwd: root,
    encoding: 'utf8',
    ...(input === undefined ? {} : { input }),
    maxBuffer: MAX_LISTING_BYTES,
    timeout: GIT_TIMEOUT_MS,
    stdio: ['pipe', 'pipe', 'pipe'],
  });
}

function nameList(listing: string): string[] {
  return listing.split('\0').filter((entry) => entry.length > 0);
}

export function trackedFiles(root: string): string[] {
  return nameList(git(root, ['ls-files', '-z']));
}

export function committedFiles(root: string, ref: string): string[] {
  return nameList(git(root, ['ls-tree', '-r', '-z', '--name-only', ref, '--', '.']));
}

export function committedSizes(root: string): Map<string, number> {
  const blobs = git(root, ['ls-files', '-s', '-z'])
    .split('\0')
    .filter((entry) => entry.length > 0)
    .map((entry) => {
      const tab = entry.indexOf('\t');
      const [mode = '', object = ''] = entry.slice(0, tab).split(' ');
      return { mode, object, file: entry.slice(tab + 1) };
    })
    .filter(({ mode }) => REGULAR_FILE_MODES.has(mode));
  if (blobs.length === 0) {
    return new Map<string, number>();
  }
  const input = `${blobs.map(({ object }) => object).join('\n')}\n`;
  const sizes = new Map(
    git(root, ['cat-file', '--batch-check=%(objectname) %(objectsize)'], input)
      .split('\n')
      .map((line): [string, string] => {
        const space = line.indexOf(' ');
        return [line.slice(0, space), line.slice(space + 1)];
      }),
  );
  return new Map(
    blobs.map(({ file, object }): [string, number] => [file, Number(sizes.get(object))]),
  );
}

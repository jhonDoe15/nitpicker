import { chmodSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import { probeBinary } from './probe.mts';

const folders: string[] = [];

function script(body: string): string {
  const folder = mkdtempSync(path.join(tmpdir(), 'nitpicker-probe-'));
  folders.push(folder);
  const file = path.join(folder, 'tool');
  writeFileSync(file, `#!/bin/sh\n${body}\n`);
  chmodSync(file, 0o755);
  return file;
}

afterEach(() => {
  for (const folder of folders.splice(0)) {
    rmSync(folder, { recursive: true, force: true });
  }
});

describe.skipIf(process.platform === 'win32')('probeBinary', () => {
  it('accepts a binary that starts', () => {
    expect(probeBinary(script('echo 1.0'))).toEqual({ usable: true });
  });

  it('names the loader error of a binary that cannot start', () => {
    const loader = 'tool: /lib/libc.so.6: version GLIBC_2.33 not found';
    const probe = probeBinary(script(`echo "${loader}" >&2\nexit 1`));
    expect(probe).toEqual({ usable: false, reason: loader });
  });

  it('reports the exit status when the binary says nothing', () => {
    expect(probeBinary(script('exit 3'))).toEqual({
      usable: false,
      reason: 'exited with status 3',
    });
  });

  it('reports a missing file', () => {
    const probe = probeBinary('/nonexistent/nitpicker-tool');
    expect(probe.usable).toBe(false);
  });

  it('runs a binary once and remembers the answer', () => {
    const file = script('echo run >> "$0.log"');
    probeBinary(file);
    probeBinary(file);
    expect(readFileSync(`${file}.log`, 'utf8').trim().split('\n')).toHaveLength(1);
  });
});

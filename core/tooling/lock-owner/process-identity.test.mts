import { existsSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { processIdentity, processNamespace } from './process-identity.mts';

function files(stat: string): (file: string) => string {
  return (file) => (file.endsWith('boot_id') ? 'boot-1\n' : stat);
}

describe('processIdentity', () => {
  it('joins the boot and the start time, past a name with spaces and parentheses', () => {
    const fields = Array.from({ length: 30 }, (_, index) => String(index + 3));

    expect(processIdentity(7, files(`7 (a) b) ${fields.join(' ')}`))).toBe('boot-1:22');
  });

  it('says nothing for a short or missing record', () => {
    expect(processIdentity(7, files('7 (node) S 1'))).toBe(undefined);
    expect(
      processIdentity(7, () => {
        throw new Error('ENOENT');
      }),
    ).toBe(undefined);
  });

  it.runIf(existsSync('/proc/self/stat'))('tells this process from another', () => {
    expect(processIdentity(process.pid)).toBe(processIdentity(process.pid));
    expect(processIdentity(process.pid)).not.toBe(processIdentity(1));
  });
});

describe('processNamespace', () => {
  it('is what the link names, and nothing without one', () => {
    expect(processNamespace(() => 'pid:[4]')).toBe('pid:[4]');
    expect(
      processNamespace(() => {
        throw new Error('ENOENT');
      }),
    ).toBe(undefined);
  });
});

import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import { misnamedConfigNotes } from './misnamed-config.mts';

const roots: string[] = [];

afterEach(() => {
  for (const root of roots.splice(0)) rmSync(root, { recursive: true, force: true });
});

function projectWith(...names: readonly string[]): string {
  const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-misnamed-'));
  roots.push(root);
  for (const name of names) writeFileSync(path.join(root, name), '{}');
  return root;
}

describe('a config under a name nitpicker does not read', () => {
  it('is named, with the name to use', () => {
    expect(misnamedConfigNotes(projectWith('nitpicker.config.jsonc'))).toEqual([
      'nitpicker.config.jsonc is not read. Rename it to nitpicker.config.json to use it.',
    ]);
  });

  it('is left alone beside a real config, and nothing is said without one', () => {
    expect(misnamedConfigNotes(projectWith('.nitpickerrc', 'nitpicker.config.json'))).toEqual([]);
    expect(misnamedConfigNotes(projectWith())).toEqual([]);
  });
});

import { mkdtempSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { withProjectLanguage } from './project-languages.mts';

describe('withProjectLanguage', () => {
  it('reads the preset of the project around the working folder when no root is given', async () => {
    expect(await withProjectLanguage({}, () => 'ran')).toBe('ran');
  });

  it('loads nothing for a config it cannot read, so that the command reports why', () => {
    const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-languages-'));
    writeFileSync(path.join(root, 'nitpicker.config.json'), '{ not json');

    expect(withProjectLanguage({ currentProjectRoot: root }, () => 'ran')).toBe('ran');
  });
});

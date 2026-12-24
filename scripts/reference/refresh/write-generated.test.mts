import { mkdirSync, readFileSync, readdirSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { temporaryRootMaker } from '../../../core/test-support/temporary-roots.mts';
import { ESLINT_REGISTRY_PART_FOLDERS } from '../eslint-registry.mjs';
import { removeStaleParts, replaceFile, writeGenerated } from './write-generated.mjs';

const temporaryRoot = temporaryRootMaker('write-generated-');

describe('writing generated files', () => {
  it('writes each file through a temporary one', () => {
    const root = temporaryRoot();

    writeGenerated(root, new Map([['a/b.json', '{}']]));

    expect(readFileSync(path.join(root, 'a/b.json'), 'utf8')).toBe('{}');
    expect(readdirSync(path.join(root, 'a'))).toEqual(['b.json']);
  });

  it('refuses a file outside the repository', () => {
    const root = temporaryRoot();

    expect(() => {
      writeGenerated(root, new Map([['../out.json', '']]));
    }).toThrow('is outside the repository');
  });

  it('removes its temporary file and fails when the target cannot be replaced', () => {
    const root = temporaryRoot();
    const temporary = path.join(root, 'new.tmp');
    mkdirSync(path.join(root, 'target/inside'), { recursive: true });
    writeFileSync(temporary, 'new');

    expect(() => {
      replaceFile(temporary, path.join(root, 'target'));
    }).toThrow(/EISDIR|ENOTEMPTY/u);
    expect(readdirSync(root)).toEqual(['target']);
  });

  it('keeps a target that Windows holds open and reports a missing one', () => {
    const root = temporaryRoot();
    const target = path.join(root, 'target');
    writeFileSync(target, 'old');
    const held = () => {
      throw Object.assign(new Error('held'), { code: 'EPERM' });
    };

    replaceFile(path.join(root, 'new.tmp'), target, held);

    expect(readFileSync(target, 'utf8')).toBe('old');
    expect(() => {
      replaceFile(path.join(root, 'new.tmp'), path.join(root, 'gone'), held);
    }).toThrow('held');
  });

  it('removes the registry parts that are no longer generated', () => {
    const root = temporaryRoot();
    const [folder = ''] = ESLINT_REGISTRY_PART_FOLDERS;
    writeGenerated(
      root,
      new Map([
        [`${folder}/kept.mts`, ''],
        [`${folder}/stale.mts`, ''],
      ]),
    );

    removeStaleParts(root, new Map([[`${folder}/kept.mts`, '']]));

    expect(readdirSync(path.join(root, folder))).toEqual(['kept.mts']);
  });
});

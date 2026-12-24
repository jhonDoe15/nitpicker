import { describe, expect, it } from 'vitest';
import { useProjects } from '../test-support/projects.mts';
import { detectProject } from './detect-project.mts';
import { isRootLevelPackage } from './root-level/root-level-package.mts';
import { loadAllLanguages, DEFAULT_PRESET } from '../../languages/language-table.mts';

await loadAllLanguages();

const project = useProjects();

describe('detection with configured test folders', () => {
  it('still reads the sources beside them', () => {
    const root = project({
      'package.json': '{}',
      'src/index.ts': 'export const value: number = 1;\n',
      'spec/index.test.ts': 'export const other = 2;\n',
      'nitpicker.config.json': '{ "layout": { "testRoots": ["spec"] } }\n',
    });

    expect(detectProject(root).preset).toBe(DEFAULT_PRESET);
  });
});

describe('a package whose only code at the root is minified', () => {
  it('gets the default preset for its root', () => {
    const root = project({
      'package.json': '{ "main": "index.min.js" }',
      'index.min.js': 'module.exports=1;\n',
    });

    const { preset, settings } = detectProject(root);

    expect([preset, settings]).toEqual([DEFAULT_PRESET, { layout: { sourceRoots: ['.'] } }]);
  });
});

describe('a package whose only code in a folder is minified', () => {
  it('gets the default preset for that folder', () => {
    const root = project({ 'package.json': '{}', 'lib/a.min.js': 'module.exports=1;\n' });

    const { preset, settings } = detectProject(root);

    expect([preset, settings]).toEqual([DEFAULT_PRESET, { layout: { sourceRoots: ['lib'] } }]);
  });
});

describe('isRootLevelPackage', () => {
  const found = { folders: [], topFiles: ['App.tsx'] };

  it.each([
    ['no package.json', {}],
    ['a package.json it cannot parse', { 'package.json': '{' }],
    ['a package.json that is not an object', { 'package.json': '[]' }],
  ])('is false with %s', (_name, files) => {
    expect(isRootLevelPackage(project(files), found)).toBe(false);
  });
  it('counts a TSX file at the root when no folder holds code', () => {
    const root = project({ 'package.json': '{}', 'App.tsx': 'export const a = 1;\n' });

    expect(isRootLevelPackage(root, found)).toBe(true);
  });
});

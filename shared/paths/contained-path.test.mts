import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { containedPath } from './contained-path.mts';

const ROOT = path.parse(process.cwd()).root;
const outside = (relative: string) => `${relative} is outside`;

describe('containedPath', () => {
  it.each([ROOT, path.join(ROOT, 'project')])('takes a file below %s', (root) => {
    expect(containedPath(root, 'a.ts', { outside })).toBe(path.join(root, 'a.ts'));
  });

  it.each([ROOT, path.join(ROOT, 'project')])('takes %s itself only when asked', (root) => {
    expect(containedPath(root, '.', { outside, includeRoot: true })).toBe(root);
    expect(() => containedPath(root, '.', { outside })).toThrow('. is outside');
  });

  it.each(['..', '../project-other/a.ts'])('refuses %s', (relative) => {
    expect(() => containedPath(path.join(ROOT, 'project'), relative, { outside })).toThrow(
      `${relative} is outside`,
    );
  });
});

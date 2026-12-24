import { describe, expect, it } from 'vitest';
import { useProjects } from '../test-support/projects.mts';
import { placeRootConfig } from './monorepo-files.mts';

const project = useProjects();
const ENTRIES = [{ path: 'web', preset: 'typescript' }];

function placed(files: Readonly<Record<string, string>>) {
  return placeRootConfig(project(files), ENTRIES)?.status;
}

describe('placeRootConfig', () => {
  it('writes the projects only where the top config lists none', () => {
    expect([
      placed({}),
      placed({ 'nitpicker.config.json': '{"projects":[]}' }),
      placed({ 'nitpicker.config.json': '{"preset":"java"}' }),
      placed({ 'nitpicker.config.json': 'not json' }),
      placeRootConfig(project({}), []),
    ]).toEqual(['created', 'unchanged', 'differs', 'differs', undefined]);
  });
});

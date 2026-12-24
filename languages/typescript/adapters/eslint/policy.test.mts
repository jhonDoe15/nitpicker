import { lstatSync, mkdirSync, readlinkSync, symlinkSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
import { realDirectoryMaker } from '../test-support/temporary-roots.mts';
import { linkDependencies, removeDependencyLinks } from './policy.mts';

const temporaryDirectory = realDirectoryMaker(afterAll);

function roots() {
  const dependencyRoot = temporaryDirectory('nitpicker-dependencies-');
  const project = temporaryDirectory('nitpicker-policy-project-');
  return { dependencyRoot, project, link: path.join(project, 'node_modules') };
}

describe('linking the dependencies of the analyzers', () => {
  it('links a root once and removes only that link', () => {
    const { dependencyRoot, project, link } = roots();

    const linked = linkDependencies({ dependencyRoot, roots: [project, project] });

    expect(linked).toEqual([{ linkPath: link, dependencyRoot }]);
    expect(readlinkSync(link)).toBe(dependencyRoot);
    removeDependencyLinks(linked);
    expect(() => lstatSync(link)).toThrow(/^ENOENT/u);
  });

  it.each([
    [
      'a prepared folder',
      (link: string) => {
        mkdirSync(link);
      },
    ],
    [
      'the expected link',
      (link: string, target: string) => {
        symlinkSync(target, link);
      },
    ],
  ])('leaves %s in place', (_name, prepare) => {
    const { dependencyRoot, project, link } = roots();
    prepare(link, dependencyRoot);

    expect(linkDependencies({ dependencyRoot, roots: [project] })).toEqual([]);
  });

  it.each([
    [
      'a file',
      (link: string) => {
        writeFileSync(link, '');
      },
    ],
    [
      'a link elsewhere',
      (link: string) => {
        symlinkSync(path.dirname(link), link);
      },
    ],
  ])('refuses to replace %s and takes back what it linked', (_name, prepare) => {
    const { dependencyRoot, project, link } = roots();
    const first = temporaryDirectory('nitpicker-policy-first-');
    prepare(link);

    expect(() => linkDependencies({ dependencyRoot, roots: [first, project] })).toThrow(
      new Error(`Refusing to replace existing dependencies at ${link}`),
    );
    expect(() => lstatSync(path.join(first, 'node_modules'))).toThrow(/^ENOENT/u);
  });
});

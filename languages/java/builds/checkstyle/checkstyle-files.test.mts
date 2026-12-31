import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { useTempProjects } from '../../../../shared/test-support/temp-projects.mts';
import { sourceFiles } from './checkstyle-files.mts';

const projectWith = useTempProjects('nitpicker-checkstyle-files-');
const TABS = '<module name="Checker"><module name="FileTabCharacter"/></module>';
const NO_TABS = '<module name="Checker"/>';
const SOURCES = {
  'Plain.java': 'class A {}\n',
  'Returns.java': 'class A {}\r\n',
  'Marked.java': '\uFEFFclass A {}\r\n',
  'MarkedTabs.java': '\uFEFF\tclass A {}\n',
  'module-info.java': 'module a {}\n',
};

function split(engine: string, format?: string) {
  const root = projectWith(SOURCES);
  const list = Object.keys(SOURCES).map((name) => path.join(root, name));
  const added =
    format === undefined ? [] : [{ name: 'Regexp', properties: { format }, messages: {} }];
  const { files, sent, left } = sourceFiles(`${list.join('\r\n')}\n`, { engine, added });
  const names = (paths: readonly string[]): string[] => paths.map((file) => path.basename(file));
  return { files: names(files), sent: names(sent), left: names(left) };
}

describe('sourceFiles', () => {
  const files = ['Plain.java', 'Returns.java', 'Marked.java', 'MarkedTabs.java'];

  it('sends every file without a byte order mark and leaves out what Checkstyle never reads', () => {
    expect(split(NO_TABS)).toEqual({ files, sent: ['Plain.java', 'Returns.java'], left: [] });
  });

  it('leaves a marked file with tabs to Checkstyle when a check looks for them', () => {
    expect(split(TABS).left).toEqual(['MarkedTabs.java']);
  });

  it('leaves files with carriage returns to Checkstyle for a pattern that sees them', () => {
    expect(split(NO_TABS, 'a\\s')).toEqual({ files, sent: ['Plain.java'], left: ['Returns.java'] });
    expect(split(NO_TABS, 'a$').left).toEqual([]);
  });
});

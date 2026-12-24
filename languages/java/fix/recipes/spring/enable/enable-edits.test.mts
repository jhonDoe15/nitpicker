import { mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import { writeFiles } from '../../../../../../core/diff/git/test-support/fixture-files.mts';
import { enableInsertions } from './enable-edits.mts';
import { missingEnableRecipe } from './missing-enable.mts';

const roots: string[] = [];

afterEach(() => {
  for (const root of roots.splice(0)) {
    rmSync(root, { recursive: true, force: true });
  }
});

const FEATURE = { annotation: 'EnableAsync', owner: 'a.b' };

function enabled(text: string, semicolon = ';'): string {
  const annotationAt = text.indexOf('@Boot');
  return enableInsertions({ text, annotationAt, features: [FEATURE], semicolon })
    .toSorted((left, right) => right.offset - left.offset)
    .reduce(
      (done, added) => done.slice(0, added.offset) + added.text + done.slice(added.offset),
      text,
    );
}

describe('enableInsertions', () => {
  it.each([
    [
      'at the top of a file with neither package nor import',
      '@Boot class App {}',
      'import a.b.EnableAsync;\n\n@EnableAsync\n@Boot class App {}',
    ],
    [
      'behind the package of a file without imports',
      'package p;\n\n  @Boot\n  class App {}\n',
      'package p;\n\nimport a.b.EnableAsync;\n\n  @EnableAsync\n  @Boot\n  class App {}\n',
    ],
    [
      'behind the static imports, after a blank line',
      'import static q.Q.of;\n@Boot\nclass App {}\n',
      'import static q.Q.of;\n\nimport a.b.EnableAsync;\n@EnableAsync\n@Boot\nclass App {}\n',
    ],
    [
      'behind an import that ends the file',
      '@Boot class App {}\nimport Z',
      '@EnableAsync\n@Boot class App {}\nimport Z\nimport a.b.EnableAsync;',
    ],
    [
      'before the first import that sorts after it',
      'import z.Z;\n@Boot\nclass App {}\n',
      'import a.b.EnableAsync;\nimport z.Z;\n@EnableAsync\n@Boot\nclass App {}\n',
    ],
  ])('writes the import %s', (_case, text, expected) => {
    expect(enabled(text)).toBe(expected);
  });
});

const APP =
  'import org.springframework.boot.autoconfigure.SpringBootApplication;\n@SpringBootApplication\nclass App {}\n';
const JOB =
  'import org.springframework.scheduling.annotation.Scheduled;\nclass Job {\n  @Scheduled(fixedRate = 1)\n  void tick() {}\n}\n';

function planned(files: Readonly<Record<string, string>>, unread: RegExp = /^$/u) {
  const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-missing-enable-'));
  roots.push(root);
  writeFiles(root, files);
  return missingEnableRecipe.plan({
    files: Object.entries(files).map(([name, text]) => ({ path: name, text })),
    read: (name) => (unread.test(name) ? undefined : files[name]),
    projectRoot: root,
    accepts: () => true,
    inputs: {},
  });
}

describe('missingEnableRecipe', () => {
  it.each([
    ['.', 'no', ''],
    ['svc/', 'more than one', 'svc/'],
  ])('says why it leaves the module %s alone', (where, count, prefix) => {
    const source = `${prefix}src/main/java/demo`;
    const apps =
      count === 'no' ? {} : { [`${source}/App.java`]: APP, [`${source}/Other.java`]: APP };

    expect(planned({ [`${source}/Job.java`]: JOB, ...apps }).notes).toEqual([
      `spring/missing-enable in ${where}: left as is, ${count} @SpringBootApplication class found`,
    ]);
  });

  it('takes no application class from a file it cannot read', () => {
    const files = { 'src/main/java/App.java': APP, 'src/main/java/Job.java': JOB };

    expect(planned(files, /App\.java$/u).fixes).toEqual([]);
  });

  it('still enables the feature of a user it cannot read', () => {
    const files = { 'src/main/java/App.java': APP, 'src/main/java/Job.java': JOB };

    expect(planned(files, /Job\.java$/u).fixes).toHaveLength(1);
  });

  it('plans nothing without a project to read', () => {
    expect(missingEnableRecipe.plan({ files: [], inputs: {} })).toEqual({ fixes: [], notes: [] });
  });
});

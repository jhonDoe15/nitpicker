import { describe, expect, it } from 'vitest';
import { wrappedCall } from '../../../languages/java/conventions/measures/test-support/wrapped-call.mts';
import {
  GOOGLE_CODE,
  HEADER,
  PALANTIR_CODE,
  useJavaStyleFixtures,
} from '../test-support/java-style-fixtures.mts';
import type { Files } from '../test-support/java-style-fixtures.mts';
import { loadAllLanguages } from '../../languages/language-table.mts';
import { fieldOf } from '../../../shared/values/readers.mts';

await loadAllLanguages();

const { follow } = useJavaStyleFixtures();

const FORMATTER = 'java.formatter';
const NONE_CODE = wrappedCall({ step: 2, last: 105 });

function filesOf(groups: Readonly<Record<string, readonly [string, number]>>): Files {
  return Object.fromEntries(
    Object.entries(groups).flatMap(([folder, [code, count]]) =>
      Array.from({ length: count }, (_, index) => [
        `src/main/java/${folder}/C${String(index)}.java`,
        code,
      ]),
    ),
  );
}

const SPLIT = filesOf({ p: [PALANTIR_CODE, 4], n: [NONE_CODE, 3], g: [GOOGLE_CODE, 3] });
const PRE_COMMIT = [
  'repos:',
  '  - repo: https://github.com/macisamuele/language-formatters-pre-commit-hooks',
  '    rev: v2.14.0',
  '    hooks:',
  '      - id: pretty-format-java',
  "        args: [--autofix, '--aosp']",
  '',
].join('\n');
const PALANTIR_IDE = [
  '<project version="4">',
  '  <component name="PalantirJavaFormatSettings">',
  '    <option name="enabled" value="true" />',
  '  </component>',
  '</project>',
].join('\n');

describe('a formatter declared outside the build', () => {
  it('checks google-java-format --aosp run by a pre-commit hook on an unclear vote', () => {
    expect(follow({ preset: 'java' }, { '.pre-commit-config.yaml': PRE_COMMIT, ...SPLIT })).toEqual(
      {
        conventions: { 'java.indentation': '4' },
        printed: `${HEADER}  Java indentation: 4 spaces (from google-java-format --aosp)\n`,
      },
    );
  });

  it('checks palantir-java-format that a checked-in IntelliJ setting turns on', () => {
    expect(
      follow({ preset: 'java' }, { '.idea/palantir-java-format.xml': PALANTIR_IDE, ...SPLIT })
        .printed,
    ).toBe(
      HEADER +
        '  Java formatter: palantir-java-format (from .idea/palantir-java-format.xml)\n' +
        '  Java indentation: 4 spaces (from palantir-java-format)\n' +
        '  Java line length: 120 columns (from palantir-java-format)\n',
    );
  });

  it('reads a CI step or a git hook that runs the formatter', () => {
    const workflow =
      'jobs:\n  format:\n    steps:\n      - run: google-java-format --dry-run --set-exit-if-changed $(git ls-files "*.java")\n';
    const hook = '#!/bin/sh\npalantir-java-format --replace $(git diff --cached --name-only)\n';

    expect(
      follow({ preset: 'java' }, { '.github/workflows/format.yml': workflow, ...SPLIT })
        .conventions,
    ).toBeUndefined();
    expect(
      fieldOf(
        follow({ preset: 'java' }, { '.githooks/pre-commit': hook, ...SPLIT }).conventions,
        FORMATTER,
      ),
    ).toBe('palantir');
  });

  const off = PALANTIR_IDE.replace('value="true"', 'value="false"');
  const ignored: [string, Files][] = [
    ['turned off in IntelliJ', { '.idea/palantir-java-format.xml': off }],
    ['in a comment', { '.pre-commit-config.yaml': '# - id: pretty-format-java\nrepos: []\n' }],
    [
      'in a trailing comment',
      {
        '.github/workflows/build.yml':
          'jobs:\n  build:\n    steps:\n      - run: ./mvnw verify # google-java-format\n',
      },
    ],
    [
      'next to the other formatter',
      {
        '.githooks/pre-commit':
          '#!/bin/sh\ngoogle-java-format -i A.java\npalantir-java-format -i B.java\n',
      },
    ],
  ];

  it.each(ignored)('ignores a formatter named %s', (_case, files) => {
    expect(fieldOf(follow({ preset: 'java' }, { ...files, ...SPLIT }).conventions, FORMATTER)).toBe(
      'none',
    );
  });

  it('lets a build file declaration win over one outside the build', () => {
    const files = {
      'build.gradle': 'spotless { java { palantirJavaFormat() } }',
      '.pre-commit-config.yaml': PRE_COMMIT,
      ...SPLIT,
    };

    expect(fieldOf(follow({ preset: 'java' }, files).conventions, FORMATTER)).toBe('palantir');
  });

  it('lets a pinned width turn off a formatter declared outside the build instead of failing the run', () => {
    expect(
      follow(
        { preset: 'java', conventions: { 'java.lineLength': '120' } },
        { '.pre-commit-config.yaml': PRE_COMMIT, ...SPLIT },
      ).conventions,
    ).toEqual({ 'java.formatter': 'none', 'java.lineLength': '120' });
  });
});

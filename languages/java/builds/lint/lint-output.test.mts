import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import { temporaryTrees } from '../../test-support/temporary-trees.mts';
import { lintedWarnings, relocated, hasUnreadWarnings, withoutWarnings } from './lint-output.mts';

const trees = temporaryTrees('nitpicker-lint-output-');

afterEach(trees.cleanup);

function stagedTree(files: Readonly<Record<string, string>>): string {
  return trees.tree(files);
}

type Block = {
  readonly file: string;
  readonly line: number;
  readonly source: string;
  readonly caret: string;
  readonly rule?: string;
};

const ORDER = [
  'package demo;',
  'import lombok.Builder;',
  'import lombok.experimental.SuperBuilder;',
  '@Builder(toBuilder = true)',
  '@SuperBuilder @Deprecated class Order {',
  '  java.util.List items;',
  '}',
  '',
].join('\n');

const WILDCARD =
  'package demo;\nimport lombok.*;\nimport com.acme.Data;\n@Value\n@Data\nclass Item {}\n';

function block(staged: string, { file, line, source, caret, rule = 'unchecked' }: Block): string[] {
  return [
    `${path.join(staged, file)}:${String(line)}: warning: [${rule}] text`,
    source,
    caret,
    '  where T is a type-variable:',
  ];
}

describe('lintedWarnings', () => {
  it('drops warnings javac puts on a Lombok annotation and keeps the rest', () => {
    const staged = stagedTree({
      'app/src/main/java/demo/Order.java': ORDER,
      'app/src/main/java/demo/Item.java': WILDCARD,
    });
    const order = 'app/src/main/java/demo/Order.java';
    const item = 'app/src/main/java/demo/Item.java';
    const log = [
      ...block(staged, { file: order, line: 4, source: '@Builder(toBuilder = true)', caret: '^' }),
      ...block(staged, {
        file: order,
        line: 5,
        source: '@SuperBuilder @Deprecated class Order {',
        caret: '^',
      }),
      ...block(staged, {
        file: order,
        line: 5,
        source: '@SuperBuilder @Deprecated class Order {',
        caret: '              ^',
      }),
      ...block(staged, {
        file: order,
        line: 6,
        source: '  java.util.List items;',
        caret: '           ^',
        rule: 'rawtypes',
      }),
      ...block(staged, { file: item, line: 4, source: '@Value', caret: '^' }),
      ...block(staged, { file: item, line: 5, source: '@Data', caret: '^' }),
      '/elsewhere/build/generated/Made.java:3: warning: [rawtypes] found raw type: List',
      '  java.util.List names;',
      '6 warnings',
      '',
    ].join('\n');

    expect(lintedWarnings(log, { staged, from: 'app', to: 'app' }).split('\n')).toEqual([
      'app/src/main/java/demo/Order.java:5: warning: [unchecked] text',
      '@SuperBuilder @Deprecated class Order {',
      '              ^',
      '  where T is a type-variable:',
      'app/src/main/java/demo/Order.java:6: warning: [rawtypes] text',
      '  java.util.List items;',
      '           ^',
      '  where T is a type-variable:',
      'app/src/main/java/demo/Item.java:5: warning: [unchecked] text',
      '@Data',
      '^',
      '  where T is a type-variable:',
      '6 warnings',
      '',
    ]);
  });

  it('keeps one copy of a warning javac repeats in each annotation processing round', () => {
    const staged = stagedTree({ 'src/A.java': 'package demo;\nclass A extends Old {}\n' });
    const extendsOld = block(staged, {
      file: 'src/A.java',
      line: 2,
      source: 'class A extends Old { void f() { old(); old(); } }',
      caret: '                ^',
      rule: 'deprecation',
    });
    const firstCall = block(staged, {
      file: 'src/A.java',
      line: 2,
      source: 'class A extends Old { void f() { old(); old(); } }',
      caret: '                                 ^',
      rule: 'deprecation',
    });
    const secondCall = block(staged, {
      file: 'src/A.java',
      line: 2,
      source: 'class A extends Old { void f() { old(); old(); } }',
      caret: '                                        ^',
      rule: 'deprecation',
    });
    const log = [
      ...extendsOld,
      ...extendsOld,
      ...firstCall,
      ...secondCall,
      ...extendsOld,
      'round 3 of the processor',
      '5 warnings',
      '',
    ];

    expect(lintedWarnings(log.join('\n'), { staged, from: '', to: '' }).split('\n')).toEqual([
      ...block('', {
        file: 'src/A.java',
        line: 2,
        source: extendsOld[1] ?? '',
        caret: extendsOld[2] ?? '',
        rule: 'deprecation',
      }),
      ...block('', {
        file: 'src/A.java',
        line: 2,
        source: firstCall[1] ?? '',
        caret: firstCall[2] ?? '',
        rule: 'deprecation',
      }),
      ...block('', {
        file: 'src/A.java',
        line: 2,
        source: secondCall[1] ?? '',
        caret: secondCall[2] ?? '',
        rule: 'deprecation',
      }),
      '5 warnings',
      '',
    ]);
  });

  it('drops a warning on a file in a folder whose name only starts like the staged one', () => {
    const staged = stagedTree({ 'src/A.java': 'package demo;\nclass A {}\n' });
    const at = { file: 'src/A.java', line: 2, source: 'class A {}', caret: '^' };
    const log = [...block(`${staged}-sibling`, at), '1 warning', ''].join('\n');

    expect(lintedWarnings(log, { staged, from: '', to: '' })).toBe('1 warning\n');
  });

  it('treats a fully qualified lombok annotation as Lombok without an import', () => {
    const staged = stagedTree({ 'src/A.java': 'package demo;\n@lombok.Builder\nclass A {}\n' });
    const log = block(staged, {
      file: 'src/A.java',
      line: 2,
      source: '@lombok.Builder',
      caret: '^',
    });

    expect(lintedWarnings(`${log.join('\n')}\n1 warning\n`, { staged, from: '', to: '' })).toBe(
      '1 warning\n',
    );
  });
});

describe('relocated', () => {
  it('writes the module paths relative to the report root', () => {
    const staged = path.join(tmpdir(), 'staged');
    const log = `${path.join(staged, 'app', 'src/A.java')}:3: error: boom\n`;

    expect(relocated(log, { staged, from: 'app', to: '' })).toBe('src/A.java:3: error: boom\n');
    expect(relocated(log, { staged, from: 'app', to: 'app' })).toBe(
      'app/src/A.java:3: error: boom\n',
    );
  });

  it('writes forward slashes for a staged tree javac printed with backslashes', () => {
    const staged = String.raw`C:\work\sources\tree`;
    const log = [
      String.raw`C:\work\sources\tree\src\demo\A.java:3: warning: [rawtypes] found raw type: List`,
      '    List names;',
      '    ^',
      '1 warning',
      '',
    ].join('\n');

    expect(lintedWarnings(log, { staged, from: '', to: 'app' }).split('\n')[0]).toBe(
      'app/src/demo/A.java:3: warning: [rawtypes] found raw type: List',
    );
  });
});

describe('hasUnreadWarnings', () => {
  it.each([
    [
      'unread warnings javac printed in another form',
      [
        'A.java:3:5: compiler.warn.raw.class.use: java.util.List',
        '- compiler.note.unchecked',
        '2 warnings',
      ],
      true,
    ],
    [
      'no unread warnings for warnings in the plain form',
      [
        'src/A.java:3: warning: [rawtypes] found raw type: List',
        '    List names;',
        '    ^',
        '1 warning',
      ],
      false,
    ],
    [
      'no unread warnings for a warning without a file',
      ['warning: [options] source value 8 is obsolete', '1 warning'],
      false,
    ],
    [
      'unread warnings javac printed in German',
      [
        'A.java:2: Warnung: [rawtypes] Raw-Typ gefunden: List',
        'class A { List names; }',
        '          ^',
        '1 Warnung',
      ],
      true,
    ],
    [
      'unread warnings javac printed in Japanese',
      [
        'A.java:2: 警告: [rawtypes] raw型が見つかりました: List',
        'class A { List names; }',
        '          ^',
        '警告1個',
      ],
      true,
    ],
    [
      'no unread warnings for a Lombok warning',
      ['src/A.java:4: warning: Not generating equals', '1 warning'],
      false,
    ],
    [
      'no unread warnings without warnings',
      ['Note: Some input files use unchecked operations.'],
      false,
    ],
  ])('tells %s', (_, lines, expected) => {
    expect(hasUnreadWarnings(`${lines.join('\n')}\n`)).toBe(expected);
  });
});

describe('withoutWarnings', () => {
  const CAST = 'src/A.java:4: warning: [cast] redundant cast to List';
  const LOG = [
    ...[CAST, '  f((List) a, (List) b);', '    ^'],
    ...[CAST, '  f((List) a, (List) b);', '              ^'],
    ...['src/A.java:5: warning: [cast] redundant cast to List', '  g((List) a);', '    ^'],
    '3 warnings',
    '',
  ];

  it('drops one warning with its source lines for each header it is given', () => {
    expect(withoutWarnings(LOG.join('\n'), [CAST])).toBe(LOG.slice(3).join('\n'));
    expect(withoutWarnings(LOG.join('\n'), [CAST, CAST])).toBe(LOG.slice(6).join('\n'));
  });

  it('leaves the log alone for no header and for one that is not in it', () => {
    expect(withoutWarnings(LOG.join('\n'), [])).toBe(LOG.join('\n'));
    expect(withoutWarnings(LOG.join('\n'), [CAST.replace('A', 'B')])).toBe(LOG.join('\n'));
  });
});

describe('lintedWarnings without enough to judge a Lombok annotation', () => {
  it('keeps a warning without a caret, and one whose source file is gone', () => {
    const staged = stagedTree({ 'src/A.java': 'import lombok.Builder;\n' });
    const noCaret = `${path.join(staged, 'src/A.java')}:3: warning: [rawtypes] text\n`;
    const gone = [
      `${path.join(staged, 'src/Gone.java')}:4: warning: [unchecked] text`,
      '@Builder class Gone {',
      '^',
      '',
    ].join('\n');

    expect(lintedWarnings(`${noCaret}${gone}`, { staged, from: '', to: '' })).toBe(
      'src/A.java:3: warning: [rawtypes] text\nsrc/Gone.java:4: warning: [unchecked] text\n@Builder class Gone {\n^\n',
    );
  });

  it('leaves a path outside the staged folder as javac wrote it', () => {
    const staged = path.join(tmpdir(), 'staged');

    expect(relocated('/elsewhere/B.java:3: error: boom\n', { staged, from: 'app', to: '' })).toBe(
      '/elsewhere/B.java:3: error: boom\n',
    );
  });
});

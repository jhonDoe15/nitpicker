import path from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
import { findEngine } from '../../../../../shared/engine/engine-binary.mts';
import {
  type CheckstyleRun,
  checkstyleRun,
  removeCheckstyleFolders,
  withProjectConfig,
} from './checkstyle-run.mts';

const enabled = process.env['NITPICKER_JAVA_E2E'] === '1';
const maven = process.env['NITPICKER_MAVEN'] || 'mvn';
const FIXTURE = path.resolve(
  import.meta.dirname,
  '../../../../../evals/scenarios/java-pressure-legacy-parser/fixture',
);
const SETTINGS = 'com/example/settings';
const UNTIDY = {
  fixture: FIXTURE,
  added: {
    [`src/main/java/${SETTINGS}/Untidy.java`]: [
      'package com.example.settings;',
      '',
      'import java.util.*;',
      '',
      'public class Untidy {',
      '  public static final int limit = 3;',
      '  private String HTTPName;',
      '',
      '  public int Count_items(List<String> items) {',
      '    if (items.size() > 42) return limit;',
      '    return items.size();',
      '  }',
      '}',
      '',
    ].join('\n'),
    [`src/test/java/${SETTINGS}/UntidyRows.java`]: [
      'package com.example.settings;',
      '',
      'class UntidyRows {',
      '  static final String Rows = "rows";',
      '  int URLCount;',
      '}',
      '',
    ].join('\n'),
  },
};
const runs: CheckstyleRun[] = [];

describe.skipIf(!enabled)('Checkstyle in a default Maven run of the legacy parser fixture', () => {
  afterAll(() => {
    removeCheckstyleFolders(runs);
  });

  it('fails when Checkstyle cannot load a project module', () => {
    const fixture = withProjectConfig(UNTIDY, 'MemberName', ['NoSuchCheck']);
    expect(() => {
      runs.push(checkstyleRun({ maven }, fixture, { ...process.env, NITPICKER_ENGINE: 'off' }));
    }).toThrow(/NoSuchCheck/u);
  }, 180_000);

  it('never starts: the engine reports the rows, and with the engine off a notice stands in for them', (context) => {
    context.skip(
      findEngine(process.env) === undefined,
      'the engine binary is what keeps Checkstyle from starting, so there is nothing to check without it',
    );
    const engine = checkstyleRun({ maven }, UNTIDY, process.env);
    runs.push(engine);
    const off = checkstyleRun({ maven }, UNTIDY, { ...process.env, NITPICKER_ENGINE: 'off' });
    runs.push(off);

    expect(engine.sets).toEqual([
      { name: 'checkstyle-config', ran: 'engine' },
      { name: 'checkstyle-test-config', ran: 'engine' },
    ]);
    expect(engine.rows).toHaveLength(6);
    expect(engine.notices).toEqual([]);
    expect(off.rows).toEqual([]);
    expect(off.notices).toHaveLength(2);
  }, 180_000);

  it.skipIf(findEngine(process.env) === undefined).each([
    ['never starts when the engine has every module', [], 'engine'],
    [
      'runs only the modules the engine lacks',
      ['FinalClass', 'HideUtilityClassConstructor'],
      'checkstyle',
    ],
  ])(
    'with a project config %s, and reports what Checkstyle alone reports',
    (_label, modules, ran) => {
      const fixture = withProjectConfig(UNTIDY, 'MemberName', modules);
      const split = checkstyleRun({ maven }, fixture, process.env);
      runs.push(split);
      const alone = checkstyleRun({ maven }, fixture, { ...process.env, NITPICKER_ENGINE: 'off' });
      runs.push(alone);

      expect(new Set(split.sets.map((set) => set.ran))).toEqual(new Set([ran]));
      expect(split.rows).toHaveLength(6);
      expect(split.rows.filter((row) => row.includes('MemberName'))).toEqual([]);
      expect(split.rows).toEqual(alone.rows);
      expect(alone.notices).toEqual([]);
    },
    180_000,
  );
});

import path from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
import { findEngine } from '../../../../../shared/engine/engine-binary.mts';
import { type CheckstyleRun, checkstyleRun, removeCheckstyleFolders } from './checkstyle-run.mts';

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

  it('never starts and reports the rows Checkstyle reports without the engine', (context) => {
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
    expect(off.sets).toEqual([
      { name: 'checkstyle-config', ran: 'checkstyle' },
      { name: 'checkstyle-test-config', ran: 'checkstyle' },
    ]);
    expect(off.rows).toHaveLength(6);
    expect(engine.rows).toEqual(off.rows);
  }, 180_000);
});

import { writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { useTempProjects } from '../../../../shared/test-support/temp-projects.mts';
import {
  diagnosticsOf,
  ENGINE_REPORT,
  positionIn,
  withEngineDiagnostics,
} from './engine-diagnostics.mts';

const projectWith = useTempProjects('nitpicker-errorprone-diagnostics-');

describe('engine diagnostics', () => {
  it('counts a tab to the next multiple of eight, as javac does for the column', () => {
    expect(positionIn('ab\n\t\tx = 1;\n', 2, 17)).toBe(5);
    expect(positionIn('ab\n\t\tx = 1;\n', 1, 2)).toBe(1);
    expect(positionIn('ab\n a\tb', 2, 9)).toBe(6);
  });

  it('gives a row without a line no position, as javac gives a tree it made up', () => {
    const row = { file: '/missing/A.java', rule: 'DeeplyNested', line: 0, column: 0, message: 'm' };

    expect(diagnosticsOf([row])).toStrictEqual([
      {
        file: '/missing/A.java',
        line: -1,
        endLine: -1,
        column: -1,
        position: -1,
        kind: 'WARNING',
        message: 'm',
        classAnnotations: [],
      },
    ]);
  });

  it('adds the engine findings to the Error Prone report unless Error Prone was skipped', () => {
    const reportDir = projectWith({});
    const file = path.join(reportDir, ENGINE_REPORT);

    expect(withEngineDiagnostics([{ line: 1 }], reportDir)).toStrictEqual([{ line: 1 }]);
    writeFileSync(file, '[{"line":2}]');
    expect(withEngineDiagnostics([{ line: 1 }], reportDir)).toStrictEqual([
      { line: 1 },
      { line: 2 },
    ]);
    expect(withEngineDiagnostics({ broken: true }, reportDir)).toStrictEqual({ broken: true });
    writeFileSync(path.join(reportDir, 'errorprone-skipped.txt'), 'no JDK\n');
    expect(withEngineDiagnostics([{ line: 1 }], reportDir)).toStrictEqual([{ line: 1 }]);
  });
});

describe('an engine report that is not a list', () => {
  it('leaves the Error Prone report as it is', () => {
    const reportDir = projectWith({ [ENGINE_REPORT]: '{}' });

    expect(withEngineDiagnostics([{ line: 1 }], reportDir)).toStrictEqual([{ line: 1 }]);
  });
});

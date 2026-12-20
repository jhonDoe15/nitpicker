import { writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { useTempProjects } from '../../../../shared/test-support/temp-projects.mts';
import { planText, readPlan } from './plan-file.mts';

const projectWith = useTempProjects('nitpicker-plan-file-');

function planFile(content: string): string {
  const file = path.join(projectWith({}), 'plan.json');
  writeFileSync(file, content);
  return file;
}

describe('readPlan', () => {
  it('reads a plan object and drops null values', () => {
    expect(readPlan(planFile('{"output":"out.xml","gone":null}'))).toEqual({ output: 'out.xml' });
  });

  it('rejects a plan that is not an object', () => {
    for (const content of ['[1]', 'null', '"text"']) {
      const file = planFile(content);
      expect(() => readPlan(file)).toThrow(`${file} must hold a rule configuration plan object`);
    }
  });

  it('rejects a plan that is not JSON', () => {
    const file = planFile('{');
    expect(() => readPlan(file)).toThrow(`${file} must hold a rule configuration plan object`);
  });
});

describe('planText', () => {
  it('returns a string entry', () => {
    expect(planText({ output: 'out.xml' }, 'output')).toBe('out.xml');
  });

  it('rejects an entry that is not a string', () => {
    expect(() => planText({ output: 3 }, 'output')).toThrow(
      'The rule configuration plan needs a string output',
    );
  });
});

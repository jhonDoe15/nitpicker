import { mkdirSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { useTempProjects } from '../../../../../shared/test-support/temp-projects.mts';
import { lombokTested, processorWholeReason, type ProcessorFacts } from './processor-whole.mts';

const projectWith = useTempProjects('nitpicker-processor-whole-');

const RUNNING: ProcessorFacts = {
  runs: true,
  kind: () => 'other',
  lombokVersions: [],
  sources: [],
  projectArguments: [],
  ownClasses: ['/classes'],
  processorOutputs: ['/generated'],
};

describe('processorWholeReason', () => {
  it('has no reason when no processor runs', () => {
    expect(
      processorWholeReason({ ...RUNNING, runs: false, ownClasses: [], processorOutputs: [] }),
    ).toBeUndefined();
  });

  it('has no reason for processors with class folders and an output folder to compare', () => {
    expect(processorWholeReason(RUNNING)).toBeUndefined();
  });

  it('names a Lombok version outside the compared range', () => {
    expect(processorWholeReason({ ...RUNNING, lombokVersions: ['1.18.36'] })).toBe(
      'it runs Lombok 1.18.36, outside the versions compared with Error Prone (1.18.38 to 1.18.48)',
    );
    expect(['1.18.38', '1.18.48', '1.18.40'].map(lombokTested)).toStrictEqual([true, true, true]);
    expect(['1.18.36', '1.18.50', '1.20.0', '1.18', '1.18.48.1'].map(lombokTested)).toStrictEqual([
      false,
      false,
      false,
      false,
      false,
    ]);
  });

  it('names Lombok next to another processor, and reads the kind only when Lombok runs', () => {
    const lombok = { ...RUNNING, lombokVersions: ['1.18.40'] };

    expect(processorWholeReason(lombok)).toBe(
      'it runs Lombok next to an annotation processor that may rewrite classes',
    );
    expect(
      processorWholeReason({
        ...RUNNING,
        kind: () => {
          throw new Error('read');
        },
      }),
    ).toBeUndefined();
  });

  it('names a lombok.config that does not mark what Lombok writes', () => {
    const root = projectWith({});
    const source = path.join(root, 'p/A.java');
    mkdirSync(path.dirname(source), { recursive: true });
    writeFileSync(source, '');
    const lombok = {
      ...RUNNING,
      kind: () => 'lombok' as const,
      lombokVersions: ['1.18.40'],
      sources: [source],
    };

    expect(processorWholeReason(lombok)).toBeUndefined();
    writeFileSync(
      path.join(root, 'lombok.config'),
      'lombok.addLombokGeneratedAnnotation = false\n',
    );
    expect(processorWholeReason(lombok)).toBe(
      'it runs Lombok under a lombok.config that does not mark what Lombok writes',
    );
  });

  it.each([
    ['projectArguments', { projectArguments: ['-proc:none'] }, 'compiles with -proc:none'],
    ['projectArguments', { projectArguments: ['-proc:only'] }, 'compiles with -proc:only'],
    ['ownClasses', { ownClasses: [] }, 'the build names no class folders'],
    ['processorOutputs', { processorOutputs: [] }, 'the folder they write sources to is missing'],
  ])('names the %s that keep processors from being compared', (_field, change, reason) => {
    expect(processorWholeReason({ ...RUNNING, ...change })).toContain(reason);
  });
});

import { mkdirSync, symlinkSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { useProjects } from '../../../../../core/init/test-support/projects.mts';
import RANGES from '../../../../../shared/library-behaviours/fixtures/npm-range-cases.json' with { type: 'json' };
import SOURCES from '../../../../../shared/library-behaviours/fixtures/npm-source-cases.json' with { type: 'json' };
import { spansAnswer } from '../../../../../shared/library-behaviours/version-spans.mts';
import { npmRangeSpans } from './npm-ranges.mts';
import { behaviourForDependencyOf, behaviourForSource, sourceAnswer } from './source-behaviour.mts';

const VERSIONS = '<2.0.0 || >=5.0.0 <6.0.0';
const FIND_JOINS = 'mikro-orm/find-joins-collections';
const CORE = '@mikro-orm/core';
const project = useProjects();

function projectOf(files: Readonly<Record<string, unknown>>): string {
  return project(
    Object.fromEntries(
      Object.entries(files)
        .filter(([, content]) => content !== undefined)
        .map(([file, content]) => [
          file,
          typeof content === 'string' ? content : JSON.stringify(content),
        ]),
    ),
  );
}

describe('a declared npm range', () => {
  it.each(RANGES)('$range $answer', ({ range, answer }) => {
    const spans = npmRangeSpans(range);
    const behaviour = npmRangeSpans(VERSIONS) ?? [];
    expect(spans === undefined ? 'unknown' : spansAnswer(spans, behaviour)).toBe(answer);
  });
});

describe('the version a source file uses', () => {
  it.each(SOURCES)('$name', ({ library, through, source, files, answer }) => {
    const root = projectOf(files);
    expect(sourceAnswer(path.join(root, source), { library, versions: VERSIONS, through })).toBe(
      answer,
    );
  });

  it('is that of the dependency beside the real folder of a linked package', () => {
    const store = 'node_modules/.pnpm/client@3.0.0/node_modules';
    const root = projectOf({
      [`${store}/client/package.json`]: { name: 'client', version: '3.0.0' },
      [`${store}/lib/package.json`]: { name: 'lib', version: '5.0.0' },
    });
    mkdirSync(path.join(root, 'node_modules'), { recursive: true });
    symlinkSync(path.join(root, store, 'client'), path.join(root, 'node_modules/client'));

    const wanted = { library: 'lib', versions: VERSIONS, through: 'client' };
    expect(sourceAnswer(path.join(root, 'src/a.ts'), wanted)).toBe('holds');
  });

  it('answers for an entry of the table', () => {
    const root = projectOf({ 'package.json': { dependencies: { [CORE]: '^6.1.0' } } });
    const file = path.join(root, 'src/a.ts');
    expect(behaviourForSource(FIND_JOINS, file)).toBe('holds');
    expect(behaviourForDependencyOf('@mikro-orm/sqlite', FIND_JOINS, file)).toBe('unknown');
  });
});

import path from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import { readForbiddenApiFindings } from '../forbidden-apis.mts';
import { createGuardProjects } from '../test-support/guard-project.mts';
import { placeDeclarations } from './declarations.mts';
import type { ForbiddenUse } from './forbidden-types.mts';
import { declaringBody, parameterTypes, withoutAnnotations } from './java-source.mts';

const guardProjects = createGuardProjects();
afterEach(() => {
  guardProjects.remove();
});

const LEGACY = 'java.util.Date';

function use(member: string, kind = 'method', className = 'demo.Audit'): ForbiddenUse {
  return {
    signature: LEGACY,
    rule: 'legacy-date-time',
    text: 'Use java.time.',
    className,
    fileName: 'Audit.java',
    file: 'Audit.java',
    declaration: { kind, member },
  };
}

const lines = (source: string | undefined, ...uses: ForbiddenUse[]) =>
  placeDeclarations(uses, () => source).map((placed) => placed.line);

describe('placing a declaration that names a banned type', () => {
  it('leaves a use without a line when its source cannot be read', () => {
    expect(lines(undefined, use('log(java.util.Date)'))).toEqual([undefined]);
  });

  it('keeps a method that is no accessor of a field placed in another file', () => {
    const field = { ...use('when', 'field'), file: 'Audit.java' };
    const method = { ...use('log()'), file: 'Gone.java' };
    const read = (file: string) =>
      file === 'Audit.java' ? 'class Audit { Date when; }' : undefined;

    expect(placeDeclarations([field, method], read).map((placed) => placed.line)).toEqual([
      1,
      undefined,
    ]);
  });

  it('keeps a use without a line when the class is not in the source', () => {
    expect(lines('class Other {}', use('log(java.util.Date)'))).toEqual([undefined]);
  });

  it('falls back to the class line when the parameter list is never closed', () => {
    expect(lines('class Audit {\n  void log(Date when', use('log(java.util.Date)'))).toEqual([1]);
  });

  it('gives the constructor with more parameters to a descriptor both match equally', () => {
    const source = ['class Audit {', '  Audit(Date a) {}', '  Audit(Date a, long b) {}', '}'].join(
      '\n',
    );

    expect(lines(source, use('<init>(java.util.Date,java.util.Date,int)'))).toEqual([3]);
  });
});

describe('reading Java declarations', () => {
  it.each([
    ['a class with no body', 'class Audit;'],
    ['a body that is never closed', 'class Audit { int x;'],
  ])('spans to the end of the text for %s', (_case, text) => {
    expect(declaringBody('demo.Audit', text)[1]).toBe(text.length);
  });

  it('keeps an annotation whose arguments are never closed', () => {
    expect(withoutAnnotations('@Named( int x')).toBe('@Named( int x');
  });

  it('reads parameter types without names or generics', () => {
    expect(parameterTypes('int, Map<String, Integer> counts')).toEqual(['int', 'Map']);
  });
});

describe('a forbidden use in a source that no longer matches the report', () => {
  const report = (line: number) =>
    [
      `ERROR: Forbidden class/interface use: ${LEGACY} [legacy-date-time: Use java.time.]`,
      `ERROR:   in demo.Audit (Audit.java:${String(line)})`,
    ].join('\n');

  it('is still reported when its line is past the end of the file', () => {
    const root = guardProjects.project({
      'Audit.java': 'class Audit {}\n',
      'reports/forbidden-apis.txt': report(40),
    });

    const findings = readForbiddenApiFindings(path.join(root, 'reports'), {
      locate: (_directory, fileName) => fileName,
      projectRoot: root,
    });

    expect(findings.map((finding) => finding.location)).toEqual([{ line: 40 }]);
  });

  it('has no location when a declaration cannot be placed', () => {
    const root = guardProjects.project({
      'reports/forbidden-apis.txt': [
        `ERROR: Forbidden class/interface use: ${LEGACY} [legacy-date-time: Use java.time.]`,
        "ERROR:   in demo.Audit (Audit.java, method declaration of 'log(java.util.Date)')",
      ].join('\n'),
    });

    const findings = readForbiddenApiFindings(path.join(root, 'reports'), {
      locate: (_directory, fileName) => fileName,
      projectRoot: root,
    });

    expect(findings.map((finding) => [finding.path, finding.location])).toEqual([
      ['Audit.java', undefined],
    ]);
  });
});

import { describe, expect, it } from 'vitest';
import type { IngestedFinding } from '../../ingest/typed/ingest-types.mts';
import { mutationMarkerFindings as untypedFindings } from './mutation-markers.mts';
import { useGitFixtures } from '../../../../core/diff/git/test-support/git-repository.mts';
import { writeFiles } from '../../../../core/diff/git/test-support/fixture-files.mts';

const { temporaryRoot } = useGitFixtures();

const mutationMarkerFindings: (context: {
  projectRoot: string;
  project: { sourceRoots: string[] };
}) => IngestedFinding[] = untypedFindings;

function context(files: Readonly<Record<string, string>>) {
  const projectRoot = temporaryRoot('nitpicker-mutation-markers-');
  writeFiles(projectRoot, files);
  return { projectRoot, project: { sourceRoots: ['src'] } };
}

const SOURCE =
  'X = 1  # pragma: no mutate\n\n\ndef f():  # pragma: no mutate function\n    return X\n';

describe('code hidden from mutmut', () => {
  it('reports each pragma: no mutate in production code at its line', () => {
    const findings = mutationMarkerFindings(
      context({ 'src/app/a.py': SOURCE, 'tests/test_a.py': 'X = 1  # pragma: no mutate\n' }),
    );

    expect(
      findings.map(({ tool, rule, path: file, location, classification }) => [
        tool,
        rule,
        file,
        location?.line,
        classification,
      ]),
    ).toEqual([
      ['mutmut', 'mutant-ignored', 'src/app/a.py', 1, 'enforceable'],
      ['mutmut', 'mutant-ignored', 'src/app/a.py', 4, 'enforceable'],
    ]);
    expect(findings[1]?.message).toBe(
      '`# pragma: no mutate function` hides this function from mutation testing. Remove it and test the code. Ignore comments and patterns are not an exception route.',
    );
  });
  it('reports production files the project do_not_mutate patterns hide, and mutate_only_covered_lines', () => {
    const findings = mutationMarkerFindings(
      context({
        'src/app/a.py': 'X = 1\n',
        'src/app/generated/b.py': 'Y = 2\n',
        'pyproject.toml':
          '[tool.mutmut]\ndo_not_mutate = ["*/tests/*", "src/app/generated/*"]\nmutate_only_covered_lines = true\n',
      }),
    );

    expect(findings.map(({ path: file, identity, message }) => [file, identity, message])).toEqual([
      [
        'src/app/generated/b.py',
        'do-not-mutate:src/app/generated/*',
        'do_not_mutate pattern "src/app/generated/*" in [tool.mutmut] of pyproject.toml hides this file from mutation testing. Remove it and test the code. Ignore comments and patterns are not an exception route.',
      ],
      [
        'pyproject.toml',
        'mutate-only-covered-lines',
        'mutate_only_covered_lines in [tool.mutmut] of pyproject.toml hides the code no test runs from mutation testing. Remove it and test the code. Ignore comments and patterns are not an exception route.',
      ],
    ]);
  });
  it('reads the setup.cfg [mutmut] section too', () => {
    const findings = mutationMarkerFindings(
      context({
        'src/app/a.py': 'X = 1\n',
        'setup.cfg': '[mutmut]\ndo_not_mutate =\n    src/app/a.py\n',
      }),
    );

    expect(findings.map(({ path: file }) => file)).toEqual(['src/app/a.py']);
  });
  it('numbers the identity of a pragma line that repeats', () => {
    const findings = mutationMarkerFindings(
      context({ 'src/app/a.py': 'x = 1  # pragma: no mutate\nx = 1  # pragma: no mutate\n' }),
    );
    const [first, second] = findings.map(({ identity }) => identity);

    expect([findings.length, second]).toEqual([2, `${String(first)}#2`]);
  });
  it('matches ? as one character, in a do_not_mutate given as one string', () => {
    const findings = mutationMarkerFindings(
      context({
        'src/app/a.py': 'X = 1\n',
        'src/app/ab.py': 'X = 1\n',
        'pyproject.toml': '[tool.mutmut]\ndo_not_mutate = "src/app/?.py"\n',
      }),
    );

    expect(findings.map(({ path: file }) => file)).toEqual(['src/app/a.py']);
  });
  it('reports nothing for a mutmut config that hides no file', () => {
    expect(
      mutationMarkerFindings(
        context({
          'src/app/a.py': 'X = 1\n',
          'pyproject.toml': '[tool.mutmut]\nsource_paths = ["src"]\n',
        }),
      ),
    ).toEqual([]);
  });
});

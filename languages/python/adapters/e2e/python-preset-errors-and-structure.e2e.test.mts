import { readFileSync } from 'node:fs';
import path from 'node:path';
import { afterAll, beforeAll, describe, expect, it } from 'vitest';
import { NO_MUTATION, SAME_NAME_SOURCES, VIOLATION } from './test-support/python-preset-data.mts';
import {
  commitBranch,
  fixture,
  gate,
  useRepositories,
} from './test-support/python-e2e-support.mts';
import type { GateResult } from './test-support/python-e2e-types.mts';
import { linkSentence } from '../../../../shared/messages/test-support/link-sentence.mts';
import { anyString, stringMatching } from './test-support/python-gate-support.mts';
import { loadLanguages } from '../../../../core/languages/language-table.mts';

await loadLanguages(['python']);

const { fixtureRepository, removeRepositories } = useRepositories();

const pythonE2eEnabled = process.env['NITPICKER_PYTHON_E2E'] === '1';

const IN_CI = {
  environment: {
    CI: 'true',
  },
};

describe.skipIf(!pythonE2eEnabled)(
  'Python preset tool errors, structure and CRAP end to end',
  () => {
    let project: string;
    beforeAll(() => {
      project = fixtureRepository(['coverage', 'mutmut', 'pytest', 'mypy']);
      commitBranch(project, 'failing-tests', {
        'pyproject.toml': `${readFileSync(path.join(fixture, 'pyproject.toml'), 'utf8')}\n[tool.pytest.ini_options]\naddopts = "-x"\n`,
        'tests/test_more.py':
          'def test_one():\n    assert 1 == 2\n\n\ndef test_two():\n    assert 2 == 3\n',
        'src/demo/bad.py': VIOLATION,
      });
      commitBranch(project, 'project-shape', {
        ...NO_MUTATION,
        'tests/test_slow.py':
          'import time\n\nimport pytest\n\n\n@pytest.fixture\ndef client(seconds):\n    time.sleep(seconds)\n    return seconds\n\n\n@pytest.mark.parametrize(\n    "seconds", [pytest.param(0, marks=pytest.mark.integration), 5.2]\n)\ndef test_waits(client):\n    assert client >= 0\n',
        'src/demo/cyc_a.py': 'from demo import cyc_b\n\n\ndef a():\n    return cyc_b.b()\n',
        'src/demo/cyc_b.py':
          'from demo import cyc_a\n\n\ndef b():\n    return 1\n\n\ndef c():\n    return cyc_a.a()\n',
        'src/demo/report.py':
          'import coverage\n\n\ndef version():\n    return coverage.__version__\n',
      });
      commitBranch(project, 'broken-environment', {
        'nitpicker.config.json': '{ "preset": "python", "python": { "environment": "nowhere" } }\n',
      });
    });
    afterAll(removeRepositories);
    it('keeps every other finding when tests fail, runs all tests despite -x, and mutates against the passing modules', async () => {
      const result = await gate(project, 'failing-tests');

      expect(result.exitCode, result.text).toBe(1);
      expect(result.json('tool-errors.json')).toEqual([
        {
          tool: 'tests',
          snapshot: 'head',
          rule: 'tests-failed',
          path: '.',
          message: [
            '2 tests fail; the static analyzers ran, and coverage and CRAP come from the tests ' +
              'that ran. Fix the tests and rerun:',
            '  tests/test_more.py:2 > test_one: assert 1 == 2',
            '  tests/test_more.py:6 > test_two: assert 2 == 3',
            'Mutation testing (mutmut) leaves out the test modules tests/test_more.py.',
          ].join('\n'),
        },
      ]);
      expect(
        result
          .json('new-findings.json')
          .filter(({ tool, path: file }) => tool === 'ruff' && file === 'src/demo/bad.py')
          .map(({ rule }) => rule),
      ).toEqual(['F401']);
    });
    it('reports a slow new test (its fixture setup counted, one unit case of an integration-marked parametrization), an import cycle and a dev-only package in production code', async () => {
      const result = await gate(project, 'project-shape', IN_CI);

      expect(result.exitCode, result.text).toBe(1);
      const shape = result
        .json('new-findings.json')
        .filter(({ rule }) =>
          ['slow-test', 'no-production-cycles', 'no-dev-dependency-in-production'].includes(rule),
        )
        .map(({ tool, rule, path: file }) => `${tool} ${rule} ${file}`);
      expect(shape).toEqual([
        'coupling no-production-cycles src/demo/cyc_a.py',
        'coupling no-production-cycles src/demo/cyc_b.py',
        'dependencies no-dev-dependency-in-production src/demo/report.py',
        'test-runtime slow-test tests/test_slow.py',
      ]);
    });
    it('reports a missing environment as a tool error', async () => {
      const result = await gate(project, 'broken-environment');

      expect(result.exitCode, result.text).toBe(2);
      const message = `No Python environment at ${path.join(project, 'nowhere')} (${path.join(project, 'nowhere/bin')} does not exist): create it, or set "python.environment". ${linkSentence('pythonEnvironment')}`;
      expect(
        result.json('tool-errors.json').sort((left, right) => left.tool.localeCompare(right.tool)),
      ).toEqual([
        { tool: 'mutation', snapshot: 'head', message },
        { tool: 'python', snapshot: 'head', message },
      ]);
    });
    describe('function structure and CRAP', () => {
      beforeAll(() => {
        commitBranch(project, 'nested-and-wide', {
          ...NO_MUTATION,
          'src/demo/nested.py':
            'def classify(rows, skip, stop, default):\n    for row in rows:\n        for cell in row:\n            if cell:\n                return cell\n    return None\n',
          'tests/test_nested.py':
            'from demo.nested import classify\n\n\ndef test_classify():\n    assert classify([[0, 5]], 0, 0, 0) == 5\n    assert classify([[0]], 0, 0, 0) is None\n',
        });
        commitBranch(project, 'legacy-edited', {
          ...NO_MUTATION,
          'src/demo/wide.py': 'def wide(a, b, c, d):\n    return a + b + c + d + 1\n',
        });
        commitBranch(project, 'legacy-grown', {
          ...NO_MUTATION,
          'src/demo/wide.py': 'def wide(a, b, c, d, e):\n    return a + b + c + d + e\n',
        });
        commitBranch(project, 'branchy-lambda', {
          ...NO_MUTATION,
          'src/demo/pipeline.py': [
            'def pipeline(items):',
            '    score = lambda v: (',
            Array.from(
              { length: 9 },
              (_, index) => `        (1 if v > ${String(index)} else 0)`,
            ).join(' +\n'),
            '    )',
            '    return [score(item) for item in items]',
            '',
          ].join('\n'),
          'tests/test_pipeline.py':
            'from demo.pipeline import pipeline\n\n\ndef test_pipeline():\n    assert pipeline([3]) == [3]\n',
        });
        commitBranch(project, 'untested-complex', {
          ...NO_MUTATION,
          ...SAME_NAME_SOURCES,
          'src/demo/branchy.py':
            'def pick(a, b, c):\n    if a:\n        return 1\n    if b:\n        return 2\n    if c:\n        return 3\n    return 4\n',
        });
      });
      const enforceable = (result: GateResult) =>
        result
          .json('new-findings.json')
          .filter(
            ({ classification, tool }) =>
              classification === 'enforceable' && ['structure', 'crap'].includes(tool),
          );
      it('fails a new async function over the structure limits with the same rules as TypeScript and Java', async () => {
        const result = await gate(project, 'nested-and-wide', IN_CI);

        expect(result.exitCode, result.text).toBe(1);
        expect(
          enforceable(result).map(({ tool, rule, symbol }) => `${tool} ${rule} ${symbol}`),
        ).toEqual([
          'structure function-control-nesting-limit classify',
          'structure function-parameters-limit classify',
        ]);
      });
      it('keeps a touched legacy async function that is still over the limit, and fails it when it grows', async () => {
        expect((await gate(project, 'legacy-edited', IN_CI)).exitCode).toBe(0);

        const grown = await gate(project, 'legacy-grown', IN_CI);

        expect(grown.exitCode, grown.text).toBe(1);
        expect(enforceable(grown)).toEqual([
          {
            tool: 'structure',
            rule: 'function-parameters-limit',
            path: 'src/demo/wide.py',
            symbol: 'wide',
            identity: anyString(),
            message:
              'wide grew from 4 to 5 parameters (limit 3). Group related parameters into one object instead of adding another. If this is intended, add {"rule":"function-parameters-limit","paths":["src/demo/wide.py"],"function":"wide","reason":"..."} to "exceptions" in nitpicker.config.json.',
            allowedForm: 'Group related parameters into one object instead of adding another.',
            exception: {
              rule: 'function-parameters-limit',
              paths: ['src/demo/wide.py'],
              function: 'wide',
              reason: '...',
            },
            exceptionList: 'exceptions',
            classification: 'enforceable',
            anchor: { key: stringMatching(/^function:\w+:text:/u) },
            location: { line: 1 },
            enclosingFunction: { name: 'wide', startLine: 1, endLine: 2 },
            ratchet: {
              key: 'function:wide:occurrence:1:parameters',
              declarationKey: stringMatching(/:declaration:/u),
              value: 5,
              worseMessage:
                'wide grew from {base} to 5 parameters (limit 3). Group related parameters into one object instead of adding another. If this is intended, add {"rule":"function-parameters-limit","paths":["src/demo/wide.py"],"function":"wide","reason":"..."} to "exceptions" in nitpicker.config.json.',
              worseAllowedForm:
                'Group related parameters into one object instead of adding another.',
              heldMessage:
                'wide: 5 parameters (limit 3), allowed because base was {base}; any increase fails.',
            },
          },
        ]);
      });
      it('scores a lambda as a unit of its own and leaves its branches out of the async function around it', async () => {
        const result = await gate(project, 'branchy-lambda', IN_CI);

        expect(result.exitCode, result.text).toBe(1);
        expect(enforceable(result)).toEqual([
          {
            tool: 'crap',
            rule: 'crap-score-limit',
            path: 'src/demo/pipeline.py',
            symbol: 'pipeline.score',
            identity: anyString(),
            message:
              'pipeline.score has CRAP 10.00 although tests cover it; score must be below 9. Reduce its branches: split a branchy part into its own function. If this is intended, add {"rule":"crap-score-limit","paths":["src/demo/pipeline.py"],"function":"pipeline.score","reason":"..."} to "exceptions" in nitpicker.config.json.',
            allowedForm: 'Reduce its branches: split a branchy part into its own function.',
            exception: {
              rule: 'crap-score-limit',
              paths: ['src/demo/pipeline.py'],
              function: 'pipeline.score',
              reason: '...',
            },
            exceptionList: 'exceptions',
            classification: 'enforceable',
            anchor: { key: stringMatching(/^function:\w+:text:/u) },
            location: { line: 2, endLine: 12 },
            enclosingFunction: { name: 'pipeline', startLine: 1, endLine: 13 },
            ratchet: {
              key: 'function:pipeline.score:crap',
              declarationKey: stringMatching(/:declaration:/u),
              value: 10,
              worseMessage:
                'pipeline.score CRAP rose from {base} to 10 (limit 9). Put new code in a new function and cover it with tests. If this is intended, add {"rule":"crap-score-limit","paths":["src/demo/pipeline.py"],"function":"pipeline.score","reason":"..."} to "exceptions" in nitpicker.config.json.',
              worseAllowedForm: 'Put new code in a new function and cover it with tests.',
              heldMessage:
                'pipeline.score: CRAP 10.00 (limit 9), allowed because base was {base}; any increase fails.',
            },
          },
        ]);
      });
      it('fails a new untested branchy async function on its CRAP score, and scores tested same-named definitions from their own lines', async () => {
        const result = await gate(project, 'untested-complex', IN_CI);

        expect(result.exitCode, result.text).toBe(1);
        expect(enforceable(result)).toEqual([
          {
            tool: 'crap',
            rule: 'crap-score-limit',
            path: 'src/demo/branchy.py',
            symbol: 'pick',
            identity: anyString(),
            message:
              'pick has CRAP 20.00; score must be below 9. Test its uncovered branches, or split a branchy part into its own function. If this is intended, add {"rule":"crap-score-limit","paths":["src/demo/branchy.py"],"function":"pick","reason":"..."} to "exceptions" in nitpicker.config.json.',
            allowedForm:
              'Test its uncovered branches, or split a branchy part into its own function.',
            exception: {
              rule: 'crap-score-limit',
              paths: ['src/demo/branchy.py'],
              function: 'pick',
              reason: '...',
            },
            exceptionList: 'exceptions',
            classification: 'enforceable',
            anchor: { key: stringMatching(/^function:\w+:text:/u) },
            location: { line: 1, endLine: 8 },
            enclosingFunction: { name: 'pick', startLine: 1, endLine: 8 },
            ratchet: {
              key: 'function:pick:crap',
              declarationKey: stringMatching(/:declaration:/u),
              value: 20,
              worseMessage:
                'pick CRAP rose from {base} to 20 (limit 9). Put new code in a new function and cover it with tests. If this is intended, add {"rule":"crap-score-limit","paths":["src/demo/branchy.py"],"function":"pick","reason":"..."} to "exceptions" in nitpicker.config.json.',
              worseAllowedForm: 'Put new code in a new function and cover it with tests.',
              heldMessage:
                'pick: CRAP 20.00 (limit 9), allowed because base was {base}; any increase fails.',
            },
          },
        ]);
      });
    });
  },
);

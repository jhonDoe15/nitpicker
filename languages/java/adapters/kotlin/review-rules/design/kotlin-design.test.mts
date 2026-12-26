import { KOTLIN_EXCEPTION_RULES } from '../../../../catalog/kotlin/rules/kotlin-rule-list.mts';
import { writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it, vi } from 'vitest';
import { writeFiles } from '../../../../../../core/diff/git/test-support/fixture-files.mts';
import { useGitFixtures } from '../../../../../../core/diff/git/test-support/git-repository.mts';
import {
  DESIGN_RULE_IDS,
  designRulesOf,
} from '../../../../../../shared/project-rules/design/design-rules.mts';
import { fieldOf, listOf } from '../../../../../../shared/values/readers.mts';
import { validateFacts } from '../../../../../../shared/rules/facts/schema.mts';
import { validateKotlinOptions } from '../../../../catalog/kotlin/kotlin-exceptions.mts';
import { kotlinDesignBundle, DESIGN_FAILURE_RULE, DESIGN_TOOL } from './kotlin-design.mts';
import { callsOf, designFindings, recordedFacts } from './test-support/design-support.mts';

const RECORDED = recordedFacts('kotlin-design');
const RECORDED_PUBLISHED = recordedFacts('kotlin-design-published');
const EMPTY = { modules: [], types: [], callables: [] };
const PREFIX = 'The design rules did not run on the Kotlin sources: ';
const { temporaryRoot } = useGitFixtures();

function reportWith(facts: string) {
  const root = temporaryRoot('nitpicker-kotlin-design-');
  writeFiles(root, { 'build/nitpicker/kotlin-facts.json': facts });
  const reportRoot = path.join(root, 'build/nitpicker');
  return { root, reportRoot };
}

function policyFile(root: string, policy: unknown) {
  const file = path.join(root, 'policy.json');
  writeFileSync(file, JSON.stringify(policy));
  return { NITPICKER_POLICY: file };
}

function failure(message: string) {
  return {
    tool: DESIGN_TOOL,
    rule: DESIGN_FAILURE_RULE,
    path: '.',
    identity: DESIGN_FAILURE_RULE,
    message: `${PREFIX}${message}`,
    classification: 'tool-error',
  };
}

describe('the recorded design facts of the fixture sources', () => {
  it('pass the facts schema as the bundle the rules read', () => {
    expect(() => {
      validateFacts(kotlinDesignBundle(RECORDED));
    }).not.toThrow();
    expect(kotlinDesignBundle(RECORDED).packages).toEqual([]);
  });
});

const REFS = 'src/refs/Refs.kt';

describe('the callables the recorded facts list as used as values', () => {
  it.each([
    [`${REFS}#Handler.first`, [`${REFS}#double`]],
    [`${REFS}#Handler.bound`, [`${REFS}#Handler.handle`]],
    [`${REFS}#Handler.unbound`, [`${REFS}#Handler.handle`]],
    [`${REFS}#Handler.stored`, [`${REFS}#triple`]],
    [`${REFS}#Handler.lookup`, [`${REFS}#negate`]],
    [`${REFS}#Handler.fromFile`, [`${REFS}#double`, `${REFS}#triple`]],
    [`${REFS}#Handler.ambiguous`, undefined],
    [`${REFS}#Handler.wrapped`, undefined],
  ])('are those of %s', (id, expected) => {
    const callable = RECORDED.callables.find((item) => item.id === id);

    expect(callable?.references).toEqual(expected);
  });

  it('are those that the top-level property initializers of a module call or reference', () => {
    const module = RECORDED.types.find((item) => item.id === REFS);

    expect(module?.references).toEqual([
      `${REFS}#double`,
      `${REFS}#triple`,
      `${REFS}#negate`,
      `${REFS}#register`,
    ]);
  });
});

const RES = 'src/shop/Resources.kt';
const LINK = `${RES}#Link`;

function callableNamed(id: string) {
  return RECORDED.callables.find((item) => item.id === id);
}

describe('the types a callable returns in the recorded facts', () => {
  it.each([
    [`${RES}#Depot.open`, LINK],
    [`${RES}#Lender.lend`, LINK],
    [`${RES}#Gateway.connect`, LINK],
    [`${RES}#openVia`, LINK],
    [`${RES}#capacityOf`, 'Int'],
  ])('are the project type id, or the written name outside the project: %s', (id, returns) => {
    expect(callableNamed(id)?.returns).toEqual(returns);
  });
});

describe('the calls on a field of the owner in the recorded facts', () => {
  it.each([
    [`${RES}#Gateway.connect`, [{ target: `${RES}#Depot.open`, line: 20, receiver: 'this.depot' }]],
    [
      `${RES}#Gateway.release`,
      [
        {
          target: `${RES}#Depot.close`,
          line: 23,
          receiver: 'this.depot',
          statement: '422:0',
        },
      ],
    ],
    [
      `${RES}#Gateway.borrow`,
      [{ target: `${RES}#Lender.lend`, line: 26, receiver: 'this.lender' }],
    ],
    [`${RES}#Gateway.lendTo`, [{ target: `${RES}#Lender.lend`, line: 28 }]],
    [`${RES}#Depot.reopen`, [{ target: `${RES}#Depot.open`, line: 12, receiver: 'this' }]],
  ])('have the receiver this.<field> and no receiver for another object: %s', (id, calls) => {
    expect(callableNamed(id)?.calls).toEqual(calls);
  });
});

describe('the abstract and interface members in the recorded facts', () => {
  it.each([
    [`${RES}#Depot.open`, ['String']],
    [`${RES}#Depot.close`, [LINK]],
    [`${RES}#Lender.lend`, undefined],
  ])('have a callable site without body facts: %s', (id, params) => {
    const { kind, calls, params: found } = callableNamed(id) ?? {};

    expect([
      kind,
      found === undefined ? undefined : listOf(found).map((param) => fieldOf(param, 'type')),
      calls,
    ]).toEqual(['method', params, undefined]);
  });

  it.each([
    [`${RES}#openVia`, `${RES}#Depot.open`, 'depot'],
    [`${RES}#closeVia`, `${RES}#Depot.close`, 'depot'],
    [`${RES}#lendVia`, `${RES}#Lender.lend`, 'lender'],
  ])('are the targets of the calls through a receiver of that type: %s', (id, target, receiver) => {
    expect(
      callsOf(callableNamed(id)).map((call) => [
        fieldOf(call, 'target'),
        fieldOf(call, 'receiver'),
      ]),
    ).toEqual([[target, receiver]]);
  });

  it('resolve a protocols contract on an abstract class to the callers of its members', () => {
    const { root, reportRoot } = reportWith(JSON.stringify({ files: [], design: RECORDED }));
    const protocols = [{ type: 'Depot', open: ['open'], close: ['close'] }];

    const findings = designFindings(reportRoot, {
      environment: policyFile(root, { protocols }),
    });

    expect(
      findings
        .filter(({ rule, path: file }) => rule === 'protocol-contract' && file === RES)
        .map(({ symbol }) => symbol)
        .filter((symbol) => symbol === 'openVia'),
    ).toEqual(['openVia']);
  });
});

describe('the recorded design facts of a published module', () => {
  it('pass the facts schema as the bundle the rules read', () => {
    expect(() => {
      validateFacts(kotlinDesignBundle(RECORDED_PUBLISHED));
    }).not.toThrow();
  });

  it('mark each exported type and each exported top-level function, and nothing else', () => {
    const marked = [...RECORDED_PUBLISHED.types, ...RECORDED_PUBLISHED.callables]
      .filter(({ published }) => published === true)
      .map(({ id, exported }) => [id, exported]);

    expect(marked).toEqual([
      ['src/lib/Api.kt#Client', true],
      ['src/lib/Api.kt#Settings', true],
      ['src/lib/Api.kt#Mode', true],
      ['src/lib/Api.kt#Transport', true],
      ['src/lib/Api.kt#Pool', true],
      ['src/lib/Api.kt', true],
      ['src/lib/Api.kt#open', true],
      ['src/lib/Api.kt#tune', true],
    ]);
  });
});

describe('kotlinDesignFindings', () => {
  it('hands the design facts and the head policy to the shared design rules for kotlin', () => {
    const { root, reportRoot } = reportWith(JSON.stringify({ files: [], design: RECORDED }));
    const policy = {
      exceptions: [{ rule: DESIGN_RULE_IDS.dataClump, paths: ['src/shop/*'], reason: 'agreed' }],
    };
    const finding = { tool: DESIGN_TOOL, rule: DESIGN_RULE_IDS.dataClump, path: 'src/a.kt' };
    const evaluator = vi.fn<(facts: unknown, options: unknown) => unknown[]>(() => [finding]);

    const findings = designFindings(reportRoot, {
      environment: policyFile(root, policy),
      evaluator,
    });

    expect(findings).toEqual([finding]);
    expect(evaluator.mock.calls).toEqual([
      [
        kotlinDesignBundle(RECORDED),
        { language: 'kotlin', analyzerName: DESIGN_TOOL, rules: designRulesOf('kotlin'), policy },
      ],
    ]);
  });

  it('runs the registered shared rules on the recorded facts without a tool error', () => {
    const { reportRoot } = reportWith(JSON.stringify({ files: [], design: RECORDED }));

    const findings = designFindings(reportRoot, { environment: {} });

    expect(findings.filter(({ classification }) => classification === 'tool-error')).toEqual([]);
  });

  it('runs on a project without production sources, which has empty design facts', () => {
    const { reportRoot } = reportWith(JSON.stringify({ files: [], design: EMPTY }));
    const evaluator = vi.fn<(facts: unknown, options: unknown) => unknown[]>(() => []);

    expect(designFindings(reportRoot, { environment: {}, evaluator })).toEqual([]);
    expect(evaluator.mock.calls[0]?.[0]).toEqual({ ...EMPTY, packages: [] });
  });

  it('reports the error the program wrote instead of design facts as a tool error', () => {
    const { reportRoot } = reportWith(JSON.stringify({ files: [], design: { error: 'boom' } }));
    const evaluator = vi.fn<(facts: unknown, options: unknown) => unknown[]>(() => []);

    expect(designFindings(reportRoot, { environment: {}, evaluator })).toEqual([failure('boom')]);
    expect(evaluator.mock.calls).toEqual([]);
  });

  it('reports a facts report without a design key as a tool error', () => {
    const { reportRoot } = reportWith(JSON.stringify({ files: [] }));

    expect(designFindings(reportRoot, { environment: {} })).toEqual([
      failure('the facts report has no "design" key, so it was written by an older plugin'),
    ]);
  });

  it('reports a facts report that cannot be read as a tool error', () => {
    const { reportRoot } = reportWith('{ not json');

    const [finding] = designFindings(reportRoot, { environment: {} });

    expect(finding?.message).toMatch(
      /^The design rules did not run on the Kotlin sources: the facts report cannot be read \(.+\)$/u,
    );
  });

  it('reports design facts the schema refuses as a tool error', () => {
    const { reportRoot } = reportWith(JSON.stringify({ files: [], design: RECORDED }));
    const evaluator = () => {
      throw new TypeError('callables[0].target must be an id');
    };

    expect(designFindings(reportRoot, { environment: {}, evaluator })).toEqual([
      failure('callables[0].target must be an id'),
    ]);
  });
});

describe('Kotlin exceptions for the design rules', () => {
  it('lists every design rule as an exception rule', () => {
    expect(
      designRulesOf('kotlin').filter((rule) => !KOTLIN_EXCEPTION_RULES.includes(rule)),
    ).toEqual([]);
  });

  it.each(designRulesOf('kotlin'))('accepts an exception for %s', (rule) => {
    expect(() => {
      validateKotlinOptions({
        preset: 'kotlin',
        exceptions: [{ rule, paths: ['src/**'], reason: 'intended' }],
      });
    }).not.toThrow();
  });
});

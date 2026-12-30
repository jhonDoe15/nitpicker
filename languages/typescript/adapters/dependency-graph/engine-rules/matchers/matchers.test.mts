import { describe, expect, it } from 'vitest';
import { matchesDependencyRule } from './dependency-matchers.mts';
import { patternCache, restrictionOf } from './rule-patterns.mts';
import { rulesByUse, validateModule } from './validations.mts';

type Fields = Record<string, unknown>;

const patterns = patternCache();
const IMPORT = ['import'];
const STEP = { name: 'src/b.ts', dependencyTypes: IMPORT };

function matches(to: Fields, dependency: Fields = {}, module: Fields = {}): boolean {
  return matchesDependencyRule(
    patterns,
    { name: 'rule', from: {}, to },
    { from: { source: 'src/a/x.ts', ...module }, to: { resolved: 'src/y.ts', ...dependency } },
  );
}

describe('dependency types of a rule', () => {
  it('match when the dependency has one of them', () => {
    expect(matches({ dependencyTypes: ['npm', 'import'] }, { dependencyTypes: IMPORT })).toBe(true);
    expect(matches({ dependencyTypes: ['npm'] }, { dependencyTypes: ['npm', 'import', 'x'] })).toBe(
      true,
    );
  });

  it('do not match when the dependency has none of them or no types', () => {
    expect(matches({ dependencyTypes: ['npm'] }, { dependencyTypes: IMPORT })).toBe(false);
    expect(matches({ dependencyTypes: ['npm'] }, {})).toBe(false);
    expect(matches({ dependencyTypes: [] }, { dependencyTypes: IMPORT })).toBe(false);
  });

  it('exclude the dependencies that have one of the types to leave out', () => {
    expect(matches({ dependencyTypesNot: ['npm'] }, { dependencyTypes: IMPORT })).toBe(true);
    expect(matches({ dependencyTypesNot: IMPORT }, { dependencyTypes: IMPORT })).toBe(false);
  });
});

describe('the license of a dependency', () => {
  it('is matched against the license pattern of the rule', () => {
    expect(matches({ license: 'MIT' }, { license: 'MIT' })).toBe(true);
    expect(matches({ license: 'MIT' }, { license: 'GPL' })).toBe(false);
    expect(matches({ license: 'MIT' }, {})).toBe(false);
  });

  it('is matched against the license pattern to leave out', () => {
    expect(matches({ licenseNot: 'GPL' }, { license: 'MIT' })).toBe(true);
    expect(matches({ licenseNot: 'GPL' }, { license: 'GPL' })).toBe(false);
  });
});

describe('the instability of a dependency', () => {
  const unstable = { instability: 1 };
  const stable = { instability: 0 };

  it('has to be more than the instability of the module for moreUnstable true', () => {
    expect(matches({ moreUnstable: true }, unstable, stable)).toBe(true);
    expect(matches({ moreUnstable: true }, stable, unstable)).toBe(false);
  });

  it('has to be no more than the instability of the module for moreUnstable false', () => {
    expect(matches({ moreUnstable: false }, stable, unstable)).toBe(true);
    expect(matches({ moreUnstable: false }, unstable, stable)).toBe(false);
  });

  it('cannot be compared when either one is unknown', () => {
    expect(matches({ moreUnstable: true }, unstable, {})).toBe(false);
    expect(matches({ moreUnstable: true }, {}, stable)).toBe(false);
  });

  it('is ignored when the rule does not ask for it', () => {
    expect(matches({}, {}, {})).toBe(true);
  });
});

describe('the ancestor test of a rule', () => {
  it('finds a dependency in a folder above the module', () => {
    expect(matches({ ancestor: true }, { resolved: 'src/y.ts' })).toBe(true);
    expect(matches({ ancestor: false }, { resolved: 'src/y.ts' })).toBe(false);
  });

  it('finds a dependency that is in the same folder or elsewhere', () => {
    expect(matches({ ancestor: false }, { resolved: 'src/a/y.ts' })).toBe(true);
    expect(matches({ ancestor: true }, { resolved: 'lib/y.ts' })).toBe(false);
  });

  it('never matches a core module or a dependency that did not resolve', () => {
    expect(matches({ ancestor: false }, { coreModule: true })).toBe(false);
    expect(matches({ ancestor: false }, { couldNotResolve: true })).toBe(false);
  });
});

describe('the dependency types of the steps of a cycle', () => {
  const cycle = [STEP, { name: 'src/a.ts', dependencyTypes: ['require'] }];

  it('are matched by a via restriction', () => {
    expect(matches({ via: { dependencyTypes: IMPORT } }, { cycle })).toBe(true);
    expect(matches({ via: { dependencyTypes: ['npm'] } }, { cycle })).toBe(false);
  });

  it('are matched by a viaOnly restriction', () => {
    expect(matches({ viaOnly: { dependencyTypes: IMPORT } }, { cycle })).toBe(false);
    expect(matches({ viaOnly: { dependencyTypes: ['import', 'require'] } }, { cycle })).toBe(true);
  });

  it('can be left out by a restriction', () => {
    expect(matches({ via: { dependencyTypesNot: ['npm'] } }, { cycle })).toBe(true);
    expect(matches({ via: { dependencyTypesNot: IMPORT } }, { cycle })).toBe(true);
    expect(matches({ viaOnly: { dependencyTypesNot: IMPORT } }, { cycle })).toBe(false);
  });
});

describe('the rule patterns', () => {
  it('read a pattern given as an expression', () => {
    expect(patterns.regExp(/^src/u).test('src/a.ts')).toBe(true);
    expect(patterns.regExp('^lib').test('src/a.ts')).toBe(false);
  });

  it('refuse a rule that has no restriction for the side asked for', () => {
    expect(() => restrictionOf({ name: 'lonely' }, 'to')).toThrow(
      'Cannot read the to of rule lonely',
    );
  });
});

describe('validating a module against dependents rules', () => {
  it('refuses to count the dependents of a module that has none recorded', () => {
    const ruleSet = {
      forbidden: [{ name: 'few', from: {}, module: { numberOfDependentsMoreThan: 1 } }],
    };

    expect(() => validateModule(patterns, rulesByUse(ruleSet), { source: 'src/a.ts' })).toThrow(
      'Cannot count the dependents of a module without dependents',
    );
  });

  it('sorts the violations whose severity is unknown', () => {
    const rule = { from: { orphan: true }, severity: 'other' };
    const ruleSet = {
      forbidden: [
        { name: 'one', ...rule },
        { name: 'two', ...rule },
      ],
    };

    expect(
      validateModule(patterns, rulesByUse(ruleSet), { source: 'src/a.ts', orphan: true }),
    ).toEqual({
      valid: false,
      rules: [
        { severity: 'other', name: 'one' },
        { severity: 'other', name: 'two' },
      ],
    });
  });
});

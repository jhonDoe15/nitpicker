type Fields = Record<string, unknown>;

type Random = { state: number };

const MULTIPLIER = 1_103_515_245;
const INCREMENT = 12_345;
const HIGH_BITS = 16;
const RARELY = 4;
const SOMETIMES = 3;
const MOST_EDGES = 4;
const EXTRA_SOURCES = 7;
const FEWEST_SOURCES = 3;
const LOCAL = 'local';
const MISSING = 'missing-name';
const CORE = 'fs';

const LOCAL_SOURCES = [
  'src/a/one.ts',
  'src/a/two.ts',
  'src/b/one.ts',
  'src/b/two.ts',
  'src/b/deep/three.ts',
  'src/c/index.ts',
  'src/shared/util.ts',
  'src/shared/$special(1).ts',
  'test/a/one.test.ts',
];
const OTHER_SOURCES = [CORE, 'node_modules/pkg/index.js', MISSING];
const TYPES = [
  [LOCAL, 'import'],
  [LOCAL, 'type-only', 'import'],
  [LOCAL, 'require'],
  ['npm', 'npm-dev'],
  ['core'],
  [LOCAL, 'dynamic-import'],
];
const PATHS = [
  '^src/a/',
  '^src/b/',
  '^src/',
  'test',
  String.raw`\.ts$`,
  '^src/([^/]+)/',
  'shared',
  '^fs$',
  'node_modules',
  'deep',
];
const TO_PATHS = [...PATHS, 'src/$1/', '^src/(?!$1/)', 'two'];

function below(chance: Random, limit: number): number {
  chance.state = (Math.imul(chance.state, MULTIPLIER) + INCREMENT) >>> 0;

  return (chance.state >>> HIGH_BITS) % limit;
}

function pick<T>(chance: Random, items: readonly T[]): T {
  const item = items[below(chance, items.length)];

  if (item === undefined) {
    throw new RangeError('Cannot pick from an empty list');
  }

  return item;
}

function sometimes<T>(chance: Random, value: () => T): T | undefined {
  return below(chance, SOMETIMES) === 0 ? value() : undefined;
}

function restriction(chance: Random, paths: readonly string[]): Fields {
  return Object.fromEntries(
    Object.entries({
      path: sometimes(chance, () => pick(chance, paths)),
      pathNot: sometimes(chance, () => pick(chance, PATHS)),
    }).filter(([, value]) => value !== undefined),
  );
}

function toRestriction(chance: Random): Fields {
  const extras: Fields[] = [
    {},
    { circular: true },
    { circular: true, via: { path: pick(chance, TO_PATHS) } },
    { circular: true, viaOnly: { pathNot: pick(chance, TO_PATHS) } },
    { circular: true, via: { dependencyTypesNot: ['type-only'] } },
    { dependencyTypes: ['npm', 'core'] },
    { dependencyTypesNot: [LOCAL] },
    { preCompilationOnly: true },
    { couldNotResolve: true },
    { dynamic: false },
    { moreThanOneDependencyType: true },
    { ancestor: true },
  ];

  return { ...restriction(chance, TO_PATHS), ...pick(chance, extras) };
}

function forbiddenRule(chance: Random, index: number): Fields {
  const kinds: (() => Fields)[] = [
    () => ({ from: restriction(chance, PATHS), to: toRestriction(chance) }),
    () => ({ from: { ...restriction(chance, PATHS), orphan: true }, to: {} }),
    () => ({
      from: restriction(chance, PATHS),
      to: { ...restriction(chance, TO_PATHS), reachable: below(chance, 2) === 0 },
    }),
    () => ({
      from: restriction(chance, PATHS),
      module: {
        ...restriction(chance, PATHS),
        [pick(chance, ['numberOfDependentsLessThan', 'numberOfDependentsMoreThan'])]:
          below(chance, SOMETIMES) + 1,
      },
    }),
  ];

  return {
    name: `rule-${String(index)}`,
    severity: pick(chance, ['error', 'warn', 'info']),
    ...pick(chance, kinds)(),
  };
}

function ruleSetOf(chance: Random): Fields {
  const forbidden = Array.from({ length: below(chance, MOST_EDGES) + 1 }, (_, index) =>
    forbiddenRule(chance, index),
  );
  const required = sometimes(chance, () => [
    {
      name: 'needs-shared',
      severity: 'warn',
      module: restriction(chance, PATHS),
      to: { path: pick(chance, TO_PATHS), ...(below(chance, 2) === 0 ? { reachable: true } : {}) },
    },
  ]);
  const allowed = sometimes(chance, () => [
    { from: restriction(chance, PATHS), to: toRestriction(chance) },
    { from: {}, to: { path: pick(chance, TO_PATHS), reachable: true } },
  ]);

  return {
    forbidden,
    ...(required === undefined ? {} : { required }),
    ...(allowed === undefined ? {} : { allowed, allowedSeverity: 'warn' }),
  };
}

function dependencyOf(chance: Random, resolved: string): Fields {
  return {
    module: resolved,
    resolved,
    ...(below(chance, RARELY) === 0 ? { name: resolved } : {}),
    dependencyTypes: pick(chance, TYPES),
    dynamic: below(chance, RARELY) === 0,
    couldNotResolve: resolved === MISSING,
    ...(below(chance, RARELY) === 0 ? { preCompilationOnly: true } : {}),
  };
}

function moduleOf(chance: Random, source: string, sources: readonly string[]): Fields {
  const local = source.startsWith('src/') || source.startsWith('test/');
  const targets = local
    ? Array.from({ length: below(chance, MOST_EDGES) }, () => pick(chance, sources))
    : [];

  return {
    source,
    ...(source === CORE ? { coreModule: true } : {}),
    ...(source === MISSING ? { couldNotResolve: true } : {}),
    dependencies: targets.map((resolved) => dependencyOf(chance, resolved)),
  };
}

export function randomCase(seed: number): {
  readonly modules: Fields[];
  readonly ruleSet: Fields;
  readonly skipAnalysisNotInRules: boolean;
} {
  const chance = { state: seed };
  const sources = [
    ...LOCAL_SOURCES.slice(0, below(chance, EXTRA_SOURCES) + FEWEST_SOURCES),
    ...OTHER_SOURCES,
  ];

  return {
    modules: sources.map((source) => moduleOf(chance, source, sources)),
    ruleSet: ruleSetOf(chance),
    skipAnalysisNotInRules: below(chance, 2) === 0,
  };
}

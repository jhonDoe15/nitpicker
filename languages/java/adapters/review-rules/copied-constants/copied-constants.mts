import { COPIED_CONSTANT_RULE } from '../../../catalog/rules/review-rule-names.mts';
import { readFileSync } from 'node:fs';
import path from 'node:path';
import { globMatcher } from '../../../../../shared/paths/glob.mts';
import {
  copiedConstantMessage as untypedCopiedConstantMessage,
  valueKey as untypedValueKey,
} from '../../../../../shared/rules/copied-constants/copied-constants.mts';
import { findingFactory } from '../../kotlin/review-rules/finding/review-finding.mts';
import { readJvmDefinitions } from '../../reuse/source/jvm-definitions.mts';
import { pathInside, sourceFilesUnder, sourceRootsOf } from '../java-sources.mts';
import { ownFilesOf } from '../../../builds/paths/module-path.mts';
import type { ImportEntry } from '../../reuse/jvm-reuse-types.mts';
import type { ReviewFinding } from '../../kotlin/review-rules/typed/review-finding-types.mts';
import type {
  Constant,
  ConstantPolicy,
  ConstantProject,
  JvmSource,
  Literal,
  MentionedConstant,
  TestLiteral,
} from './constant-types.mts';
import { mainConstants } from './jvm-constants.mts';
import { testLiterals } from './test-literals.mts';

const valueKey: (literal: Literal) => string = untypedValueKey;
const copiedConstantMessage: (parts: {
  names: string[];
  owner: string;
  literal: Literal;
  pin: string;
}) => string = untypedCopiedConstantMessage;
const matcherOf: (glob: string) => Matcher = globMatcher;

type Matcher = { test: (file: string) => boolean };

export const COPIED_CONSTANT_PIN = 'assertEquals({value}, {name})';
function parsedSources(
  projectRoot: string,
  roots: readonly string[],
  {
    others,
    kotlin,
    excluded,
  }: { others: readonly string[]; kotlin: boolean; excluded: readonly Matcher[] },
): JvmSource[] {
  const extensions = kotlin ? ['.java', '.kt'] : ['.java'];
  const ownFiles = ownFilesOf(projectRoot, others);
  const files = [...new Set(roots)]
    .flatMap((root) =>
      sourceFilesUnder(pathInside(projectRoot, root), extensions)
        .map((full) => path.relative(projectRoot, full).replaceAll('\\', '/'))
        .filter(ownFiles(root)),
    )
    .filter((file) => !excluded.some((matcher) => matcher.test(file)));
  return [...new Set(files)].map((file) => ({
    file,
    kotlin: file.endsWith('.kt'),
    parsed: readJvmDefinitions(readFileSync(pathInside(projectRoot, file), 'utf8'), {
      kotlin: file.endsWith('.kt'),
      nested: true,
    }),
  }));
}

function imported(imports: readonly ImportEntry[], target: string): boolean {
  return imports.some(({ path: name, wildcard }) => !wildcard && name === target);
}

function onDemand(imports: readonly ImportEntry[], owner: string): boolean {
  return imports.some(({ path: name, wildcard }) => wildcard && name === owner);
}

function ownerNames(test: JvmSource, constant: Constant): string[] {
  const { imports, packageName } = test.parsed;
  const types = (constant.owner ?? '').split('.');
  return types.flatMap((type, depth) => {
    const outer = [constant.packageName, ...types.slice(0, depth)].join('.');
    const qualified = `${outer}.${type}`;
    const aliases = imports.flatMap(({ path: name, alias }) =>
      alias !== undefined && name === qualified ? [alias] : [],
    );
    const visible =
      (depth === 0 && packageName === constant.packageName) ||
      imported(imports, qualified) ||
      onDemand(imports, outer);
    return [...(visible ? [type] : []), ...aliases];
  });
}

function memberImport(
  test: JvmSource,
  constant: Constant,
  prefix: string,
): ImportEntry | undefined {
  return test.parsed.imports.find(
    ({ path: name, wildcard }) =>
      (!wildcard && name === `${prefix}.${constant.name}`) || (wildcard && name === prefix),
  );
}

function isName(name: string | undefined): name is string {
  return name !== undefined && name !== '';
}

function sees(
  test: JvmSource,
  constant: Constant,
  namesOwner: (constant: Constant) => boolean,
): string[] | undefined {
  if (constant.owner === undefined) {
    if (!test.kotlin) {
      return undefined;
    }
    const direct = memberImport(test, constant, constant.packageName);
    const samePackage = test.parsed.packageName === constant.packageName;
    return samePackage || direct !== undefined
      ? [constant.name, direct?.alias].filter(isName)
      : undefined;
  }
  const member = memberImport(test, constant, `${constant.packageName}.${constant.owner}`);
  if (member !== undefined) {
    return [constant.name, member.alias].filter(isName);
  }
  return namesOwner(constant) ? [constant.name] : undefined;
}

function ownerLookup(
  test: JvmSource,
  identifiers: ReadonlySet<string>,
): (constant: Constant) => boolean {
  const named = new Map<string, boolean>();
  return (constant) => {
    const key = [constant.packageName, constant.owner].join('\n');
    const known = named.get(key);
    if (known !== undefined) {
      return known;
    }
    const found = ownerNames(test, constant).some((name) => identifiers.has(name));
    named.set(key, found);
    return found;
  };
}

function visibleConstants(
  test: JvmSource,
  constants: readonly Constant[],
): Map<string, MentionedConstant[]> {
  const identifiers = new Set(
    test.parsed.tokens
      .slice(test.parsed.headerEnd)
      .filter(({ kind }) => kind === 'identifier')
      .map(({ text }) => text),
  );
  const namesOwner = ownerLookup(test, identifiers);
  const byValue = new Map<string, MentionedConstant[]>();
  for (const constant of constants) {
    const mentions = sees(test, constant, namesOwner);
    if (mentions === undefined) {
      continue;
    }
    const key = valueKey(constant.value);
    const group = byValue.get(key) ?? [];
    byValue.set(key, group);
    group.push({ ...constant, mentions });
  }
  return byValue;
}

function displayName(constant: Constant): string {
  return constant.owner === undefined ? constant.name : `${constant.owner}.${constant.name}`;
}

function namedNearby(
  test: JvmSource,
  literal: TestLiteral,
  copied: readonly MentionedConstant[],
): MentionedConstant[] {
  if (literal.value.kind !== 'number') {
    return [...copied];
  }
  const scope = literal.scope();
  return copied.filter(
    (constant) =>
      constant.mentions.some((name) => scope.has(name)) ||
      ownerNames(test, constant).some((name) => scope.has(name)),
  );
}

function testFindings(test: JvmSource, constants: readonly Constant[]): ReviewFinding[] {
  const finding = findingFactory();
  const byValue = visibleConstants(test, constants);
  if (byValue.size === 0) {
    return [];
  }
  return testLiterals(test.parsed, { kotlin: test.kotlin }).flatMap((literal) => {
    const copied = namedNearby(test, literal, byValue.get(valueKey(literal.value)) ?? []);
    if (copied.length === 0) {
      return [];
    }
    const names = literal.names();
    if (copied.some(({ mentions }) => mentions.some((name) => names.has(name)))) {
      return [];
    }
    const sorted = copied.toSorted((left, right) =>
      displayName(left).localeCompare(displayName(right)),
    );
    const shown = [...new Set(sorted.map(displayName))];
    const [symbol = ''] = shown;
    return [
      finding({
        rule: COPIED_CONSTANT_RULE,
        file: test.file,
        line: literal.line,
        symbol,
        key: `${symbol}:${valueKey(literal.value)}`,
        message: copiedConstantMessage({
          names: shown,
          owner: [...new Set(sorted.map(({ file }) => file))].join(' and '),
          literal: literal.value,
          pin: COPIED_CONSTANT_PIN,
        }),
      }),
    ];
  });
}

export function readCopiedConstantFindings(
  projectRoot: string,
  {
    projects,
    kotlin,
    policy = {},
  }: {
    projects: readonly ConstantProject[];
    kotlin: boolean;
    policy?: ConstantPolicy;
  },
): ReviewFinding[] {
  const excluded = (policy.exclude ?? []).map((glob) => matcherOf(glob));
  function rootsOf(test: boolean): string[] {
    return projects.flatMap((project) => sourceRootsOf(project, { kotlin, test }));
  }
  const [main, testRoots] = [rootsOf(false), rootsOf(true)];
  const tests = parsedSources(projectRoot, testRoots, { others: main, kotlin, excluded });
  if (tests.length === 0) {
    return [];
  }
  const constants = mainConstants(
    parsedSources(projectRoot, main, { others: testRoots, kotlin, excluded }),
  );
  if (constants.length === 0) {
    return [];
  }
  return tests.flatMap((test) => testFindings(test, constants));
}

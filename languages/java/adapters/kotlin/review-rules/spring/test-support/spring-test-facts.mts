import { readFileSync } from 'node:fs';
import { present } from '../../../../../../../shared/near-duplicates/tree-sitter/shape-nodes.mts';
import {
  listOf,
  fieldOf,
  fieldsOf,
  parseJson,
} from '../../../../../../../shared/values/readers.mts';
import { findingFactory as untypedFindingFactory } from '../../finding/review-finding.mts';
import { springFindings as untypedSpringFindings } from '../spring-findings.mts';
import { springViews as untypedSpringViews } from '../view/spring-view.mts';
import { testMethod as baseTestMethod, type RuleFinding } from '../../test-support/facts.mts';

import { file as looseFile, type Loose } from '../../test-support/loose-facts.mts';
import type { SpringFile } from '../typed/spring-facts.mts';
import type { SpringView as TypedSpringView } from '../typed/spring-shapes.mts';

export {
  file,
  fn,
  importOf,
  klass,
  parameter,
  property,
  testFile,
} from '../../test-support/loose-facts.mts';
export type { Loose };

export type SpringView = {
  file: { file: string; invocations: { line: number; scope: number }[] };
  typeOf: (scope: number, text: string) => unknown;
};

type ViewInput = {
  files: Loose[];
  projectFiles: Loose[];
  projectRoot: string;
  javaRoots: string[];
};

export const findingFactory: () => unknown = untypedFindingFactory;

function isFinding(value: unknown): value is RuleFinding {
  return typeof value === 'object' && value !== null && 'rule' in value && 'symbol' in value;
}

function isView(value: unknown): value is SpringView {
  return (
    typeof value === 'object' &&
    value !== null &&
    'file' in value &&
    'typeOf' in value &&
    typeof value.typeOf === 'function'
  );
}

export function fixtureFacts(factsPath: string): Loose[] {
  return listOf(fieldOf(parseJson(readFileSync(factsPath, 'utf8')), 'files')).map(fieldsOf);
}

export function springFindings(files: Loose[], options: Loose): RuleFinding[] {
  const found: unknown = Reflect.apply(untypedSpringFindings, undefined, [files, options]);
  return listOf(found).filter(isFinding);
}

export function springViews(input: ViewInput): SpringView[] {
  const found: unknown = Reflect.apply(untypedSpringViews, undefined, [input]);
  return listOf(found).filter(isView);
}

export function run(
  rule: (files: never, options: never) => unknown,
  files: Loose[],
  options: Loose = {},
): RuleFinding[] {
  const found: unknown = Reflect.apply(rule, undefined, [
    files,
    { finding: findingFactory(), projectRoot: '/nonexistent', ...options },
  ]);
  return listOf(found).filter(isFinding);
}

export function sourceFile(overrides: Loose): Loose {
  return looseFile({
    scopes: [],
    invocations: [],
    locals: [],
    catches: [],
    literals: [],
    nullReturns: [],
    exceptionUses: [],
    throws: [],
    ...overrides,
  });
}

export function scope(id: number, k: string, overrides: Loose = {}): Loose {
  return { id, k, ...overrides };
}

export function factsView(overrides: Partial<SpringFile>): TypedSpringView {
  const source: SpringFile = {
    file: 'Sample.kt',
    test: false,
    package: '',
    imports: [],
    classes: [],
    functions: [],
    properties: [],
    scopes: [],
    invocations: [],
    exceptionUses: [],
    literals: [],
    nullReturns: [],
    catches: [],
    ...overrides,
  };
  const input = { files: [source], projectFiles: [source], projectRoot: '/nonexistent' };
  return present(untypedSpringViews(input)[0]);
}

export function testMethod(name = 'waits'): Loose {
  return { ...baseTestMethod(name) };
}

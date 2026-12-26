import { keepResults } from '../../jpa/jpa-source-filters.mts';
import type { SarifLog } from '../../jpa/jpa-types.mts';
import { maskKotlinSource } from '../../../source/kotlin/kotlin-literals.mts';
import { classesIn } from '../../spring/unbound-keys/classes/class-members.mts';
import { SPRING_MANAGED_CLASSES } from '../../kotlin/review-rules/spring/spring-types.mts';
import { blankLiterals } from '../../review-rules/java-sources.mts';
import { textOf } from '../../../../../shared/values/readers.mts';
import { sourceTextReader } from '../function-locator.mts';

const BEANS = new Set([
  ...SPRING_MANAGED_CLASSES,
  'org.springframework.boot.context.properties.ConfigurationProperties',
]);
const IMPORT = /\bimport\s+([\w.]+\*?)/gu;
const DECLARATION = /@([\w.]+)(?:\s*\((?:[^()]|\([^()]*\))*\))?|\bclass\s+([\w$]+)|[;{}]/gu;
const DECLARED_TYPE = String.raw`(?<![@\w.])(?:class|record|enum|interface|object)\s+(?!(?:class|interface)\b)([A-Za-z_]\w*)`;
const NESTING_TOKEN = String.raw`[;{}()]|\b(?:fun|val|var)\b`;
const NESTING = new RegExp(`${DECLARED_TYPE}|${NESTING_TOKEN}`, 'gu');

type NestingState = {
  readonly open: (string | undefined)[];
  pending: string | undefined;
  depth: number;
};

function moved(state: NestingState, token: string | undefined): void {
  if (token === '(') {
    state.depth += 1;
  } else if (token === ')') {
    state.depth -= 1;
  } else if (token === '{') {
    state.open.push(state.pending);
    state.pending = undefined;
  } else if (token === '}') {
    state.open.pop();
  } else if (state.depth === 0) {
    state.pending = undefined;
  }
}

function chainsByOffset(code: string): Map<number, string> {
  const chains = new Map<number, string>();
  const state: NestingState = { open: [], pending: undefined, depth: 0 };
  for (const match of code.matchAll(NESTING)) {
    const [token, name] = match;
    if (name === undefined) {
      moved(state, token);
    } else {
      chains.set(
        match.index,
        [...state.open.filter((entry) => entry !== undefined), name].join('$'),
      );
      state.pending = name;
    }
  }
  return chains;
}

function named(subject: string, chain: string): boolean {
  return subject === chain || subject.endsWith(`.${chain}`);
}

function springAnnotation(name: string, imports: Set<string>): boolean {
  if (name.includes('.')) {
    return BEANS.has(name);
  }
  return [...BEANS].some(
    (type) =>
      type.endsWith(`.${name}`) &&
      (imports.has(type) || imports.has(`${type.slice(0, -name.length)}*`)),
  );
}

function managedClasses(source: string): Set<string> {
  const code = blankLiterals(source);
  const imports = new Set([...code.matchAll(IMPORT)].map((match) => textOf(match[1])));
  const chains = chainsByOffset(code);
  const beans = new Set<string>();
  let managed = false;
  for (const match of code.matchAll(DECLARATION)) {
    const [, annotation, name] = match;
    if (annotation !== undefined) {
      managed ||= springAnnotation(annotation, imports);
      continue;
    }
    if (managed && name !== undefined) {
      beans.add(chains.get(match.index) ?? name);
    }
    managed = false;
  }
  return beans;
}

const COLLECTION = /^(kotlin\.collections\.)?(List|Set|Map)\s*</u;
const OTHER_IMPORT =
  /\bimport\s+(?!kotlin\.collections\.(?:List|Set|Map)\b)([\w.]+)(?:\s+as\s+(\w+))?/gu;

function collectionNames(
  members: readonly { readonly name: string; readonly type?: string | undefined }[],
  shadowed: ReadonlySet<string | undefined>,
): string[] {
  return members
    .filter((member) => {
      const match = COLLECTION.exec(member.type ?? '');
      return match !== null && (match[1] !== undefined || !shadowed.has(match[2]));
    })
    .map((member) => member.name);
}

function readOnlyProperties(source: string): Map<string, Set<string>> {
  const { code } = maskKotlinSource(source);
  const shadowed = new Set(
    [...code.matchAll(OTHER_IMPORT)].map(([, type, alias]) => alias ?? type?.split('.').at(-1)),
  );
  const chains = chainsByOffset(code);
  const properties = new Map<string, Set<string>>();
  for (const declaration of classesIn({ code, kotlin: true })) {
    const chain = textOf(chains.get(declaration.offset));
    const names = collectionNames(declaration.members, shadowed);
    if (names.length > 0) {
      properties.set(chain, new Set([...(properties.get(chain) ?? []), ...names]));
    }
  }
  return properties;
}

const ACCESSOR_PREFIXES = new Map([
  ['EI_EXPOSE_REP', 'get'],
  ['EI_EXPOSE_REP2', 'set'],
]);

function accessor(
  rule: string | undefined,
  method: string,
  field: unknown,
): { readonly owner: string; readonly name: string } | undefined {
  const prefix = ACCESSOR_PREFIXES.get(textOf(rule));
  if (prefix === undefined || typeof field !== 'string') {
    return undefined;
  }
  const split = field.lastIndexOf('.');
  const name = field.slice(split + 1);
  if (split <= 0 || name === '') {
    return undefined;
  }
  const signature = method.replace(/\(.*/su, '');
  const owner = signature.slice(0, signature.lastIndexOf('.'));
  const expected = prefix + name.charAt(0).toUpperCase() + name.slice(1);
  const matches = signature.slice(owner.length + 1) === expected;
  return matches && named(owner, field.slice(0, split)) ? { owner, name } : undefined;
}

export function withSpotbugsSourceContext(log: SarifLog, projectRoot: string): SarifLog {
  const read = sourceTextReader(projectRoot);
  const beans = new Map<string, Set<string>>();
  const properties = new Map<string, Map<string, Set<string>>>();
  return keepResults(log, (result) => {
    const file = result.locations?.[0]?.physicalLocation?.artifactLocation?.uri;
    const [subject, field] = result.message?.arguments ?? [];
    if (file === undefined || typeof subject !== 'string') {
      return true;
    }
    if (result.ruleId === 'CT_CONSTRUCTOR_THROW') {
      const managed = beans.get(file) ?? managedClasses(read(file) ?? '');
      beans.set(file, managed);
      return ![...managed].some((chain) => named(subject, chain));
    }
    const property = accessor(result.ruleId, subject, field);
    if (property === undefined || !file.endsWith('.kt')) {
      return true;
    }
    const collections = properties.get(file) ?? readOnlyProperties(read(file) ?? '');
    properties.set(file, collections);
    return ![...collections].some(
      ([chain, names]) => named(property.owner, chain) && names.has(property.name),
    );
  });
}

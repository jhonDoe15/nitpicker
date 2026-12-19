import { keepResults } from '../../jpa/jpa-source-filters.mts';
import type { SarifLog } from '../../jpa/jpa-types.mts';
import { SPRING_MANAGED_CLASSES } from '../../kotlin/review-rules/spring/spring-types.mts';
import { blankLiterals } from '../../review-rules/java-sources.mts';
import { sourceTextReader } from '../function-locator.mts';

const BEANS = new Set([
  ...SPRING_MANAGED_CLASSES,
  'org.springframework.boot.context.properties.ConfigurationProperties',
]);
const IMPORT = /\bimport\s+([\w.]+\*?)/gu;
const DECLARATION = /@([\w.]+)(?:\s*\((?:[^()]|\([^()]*\))*\))?|\bclass\s+([\w$]+)|[;{}]/gu;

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
  const imports = new Set([...code.matchAll(IMPORT)].map((match) => match[1] ?? ''));
  const beans = new Set<string>();
  let managed = false;
  for (const [, annotation, name] of code.matchAll(DECLARATION)) {
    if (annotation !== undefined) {
      managed ||= springAnnotation(annotation, imports);
      continue;
    }
    if (managed && name !== undefined) {
      beans.add(name);
    }
    managed = false;
  }
  return beans;
}

export function withoutBeanConstructors(log: SarifLog, projectRoot: string): SarifLog {
  const read = sourceTextReader(projectRoot);
  const byFile = new Map<string, Set<string>>();
  return keepResults(log, (result) => {
    const file = result.locations?.[0]?.physicalLocation?.artifactLocation?.uri;
    const [owner] = result.message?.arguments ?? [];
    if (
      result.ruleId !== 'CT_CONSTRUCTOR_THROW' ||
      file === undefined ||
      typeof owner !== 'string'
    ) {
      return true;
    }
    const beans = byFile.get(file) ?? managedClasses(read(file) ?? '');
    byFile.set(file, beans);
    return !beans.has(owner.split(/[.$]/u).at(-1) ?? '');
  });
}

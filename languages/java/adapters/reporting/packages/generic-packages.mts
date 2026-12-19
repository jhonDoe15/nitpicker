import { compareText } from '../../../../../shared/paths/path-order.mts';
import { exceptionMatcher } from '../../../../../shared/rules/exceptions.mts';
import {
  fieldOf,
  fieldsOf,
  listOf,
  optionalText,
  textOf,
} from '../../../../../shared/values/readers.mts';
import { inModule } from '../../../builds/paths/module-path.mts';
import { blankLiterals, packageOf } from '../../review-rules/java-sources.mts';
import { sourceTextReader } from '../function-locator.mts';

const RULE = 'GenericPackageName';
type Member = { index: number; file: string; name: string };

export function groupGenericPackages(
  findings: readonly unknown[],
  projectRoot: string,
  options: Readonly<Record<string, unknown>>,
): readonly unknown[] {
  const members = new Map<string, Member[]>();
  const source = sourceTextReader(projectRoot);
  const excepted = exceptionMatcher(listOf(options['exceptions']));
  const modulePath = optionalText(options['modulePath']);
  for (const [index, finding] of findings.entries()) {
    if (fieldOf(finding, 'rule') !== RULE) {
      continue;
    }
    const file = textOf(fieldOf(finding, 'path'));
    const tool = textOf(fieldOf(finding, 'tool'));
    if (excepted(`${tool}/${RULE}`, inModule(modulePath, file))) {
      continue;
    }
    const name = packageOf(blankLiterals(source(file) ?? ''));
    if (name !== '') {
      const key = `${tool}/${name}`;
      const group = members.get(key) ?? [];
      group.push({ index, file, name });
      members.set(key, group);
    }
  }
  if (members.size === 0) {
    return findings;
  }
  const result = [...findings];
  for (const group of members.values()) {
    if (group.length > 1) {
      combine(result, group);
    }
  }
  return result.filter((finding) => finding !== undefined);
}

function combine(result: unknown[], group: Member[]): void {
  const sorted = group.sort((left, right) => compareText(left.file, right.file));
  const [first, ...rest] = sorted;
  if (first === undefined) {
    return;
  }
  const files = [...new Set(sorted.map(({ file }) => file))];
  const finding = fieldsOf(result[first.index]);
  result[first.index] = {
    ...finding,
    message: `Package ${first.name} is declared in ${files.join(', ')}. ${textOf(finding['message'])}`,
  };
  for (const member of rest) {
    result[member.index] = undefined;
  }
}

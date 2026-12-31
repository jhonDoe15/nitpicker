import path from 'node:path';
import type { StrictElement } from '../strict-xml.mts';
import { childrenOf } from '../sure-rules.mts';

const CATEGORY = 'category/';

function hasRepeats(names: readonly string[]): boolean {
  return new Set(names).size < names.length;
}

function namesOf(elements: readonly StrictElement[], attribute: string): string[] {
  return elements.flatMap(({ attrs }) => attrs.get(attribute) ?? []);
}

function isQuietRule(rule: StrictElement, rules: ReadonlySet<string>): boolean {
  const reference = rule.attrs.get('ref') ?? '';
  const excluded = childrenOf(rule, 'exclude');
  const properties = childrenOf(rule, 'properties').map(({ children }) =>
    namesOf(children, 'name'),
  );
  return (
    namesOf(excluded, 'name').every((name) => rules.has(`${reference}/${name}`)) &&
    !properties.some(hasRepeats)
  );
}

/**
 * Whether PMD surely has nothing to warn about in a ruleset that it loads. A warning quotes the lines
 * around it, and PMD then reads a `{` among them as a place in its own message and drops the ruleset.
 * `rules` holds the reference of every rule that PMD ships.
 */
export function isQuiet(root: StrictElement, rules: ReadonlySet<string>): boolean {
  const written = childrenOf(root, 'rule');
  const references = namesOf(written, 'ref');
  const own = written.filter(({ attrs }) => !attrs.has('ref'));
  const names = [
    ...references.filter((reference) => rules.has(reference)).map((it) => path.posix.basename(it)),
    ...namesOf(own, 'name'),
  ];
  const sets = new Set(references.filter((reference) => !rules.has(reference)));
  const isApart = references.every(
    (reference) => !rules.has(reference) || !sets.has(path.posix.dirname(reference)),
  );
  return (
    (root.attrs.get('name') ?? '').trim() !== '' &&
    childrenOf(root, 'description').length > 0 &&
    !hasRepeats(references) &&
    !hasRepeats(names) &&
    isApart &&
    [...sets].every((set) => set.startsWith(CATEGORY) || references.length === 1) &&
    written.every((rule) => isQuietRule(rule, rules))
  );
}

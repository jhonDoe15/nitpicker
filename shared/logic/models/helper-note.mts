import { foldTerm } from '../terms.mts';
import type { NamedTest, Term } from '../typed/term-types.mts';

function helpersIn(root: Term): NamedTest[] {
  return foldTerm<NamedTest[]>(root, (node, children) => [
    ...(node.helper === undefined ? [] : [node.helper]),
    ...children.flat(),
  ]);
}

export function helperNote(terms: readonly Term[]): string {
  const helpers = terms.flatMap((root) => helpersIn(root));
  const named = helpers.filter(
    ({ name }, index) => helpers.findIndex((each) => each.name === name) === index,
  );
  return named.map(({ name, text }) => `, and \`${name}\` tests \`${text}\``).join('');
}

import { chainOf } from '../../../../../../../shared/traversal.mts';

type OpenGroup = {
  readonly names: readonly (number | string)[];
  readonly around: OpenGroup | undefined;
  isOptional: boolean;
  hasAlternatives: boolean;
};

const TOKEN =
  /\\.|\[(?:\\.|[^\]\\])*\]|\((?:\?(?:<([^>=!]+)>|<?[=!]|[\w-]*:))?|\)(?:[*?]|\{0+[,}])?|\|/gsu;

function isRequired(group: OpenGroup): boolean {
  return chainOf(group, ({ around }) => around).every(
    (each) => !each.isOptional && (each === group || !each.hasAlternatives),
  );
}

function groupsOf(pattern: string): readonly OpenGroup[] {
  const root = { names: [0], around: undefined, isOptional: false, hasAlternatives: false };
  const groups: OpenGroup[] = [root];
  let captures = 0;
  let current: OpenGroup = root;
  for (const [token, name] of pattern.matchAll(TOKEN)) {
    if (token.startsWith('(')) {
      captures += token === '(' || name !== undefined ? 1 : 0;
      const names = token === '(' ? [captures] : name === undefined ? [] : [captures, name];
      const isOptional = token.endsWith('!');
      current = { names, around: current, isOptional, hasAlternatives: false };
      groups.push(current);
    } else if (token.startsWith(')')) {
      current.isOptional ||= token.length > 1;
      current = current.around ?? root;
    } else if (token === '|') {
      current.hasAlternatives = true;
    }
  }
  return groups;
}

export function requiredGroups(pattern: string): ReadonlySet<number | string> {
  return new Set(
    groupsOf(pattern)
      .filter(isRequired)
      .flatMap(({ names }) => names),
  );
}

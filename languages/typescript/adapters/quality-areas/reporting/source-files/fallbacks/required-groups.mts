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
    (each) => !(each.isOptional || (each !== group && each.hasAlternatives)),
  );
}

function capturedNames(token: string, name: string | undefined, index: number) {
  if (token === '(') {
    return [index];
  }
  return name === undefined ? [] : [index, name];
}

function closed(group: OpenGroup, token: string): void {
  group.isOptional ||= token.length > 1;
}

function groupsOf(pattern: string): readonly OpenGroup[] {
  const root = { names: [0], around: undefined, isOptional: false, hasAlternatives: false };
  const groups: OpenGroup[] = [root];
  let current: OpenGroup = root;
  for (const [token, name] of pattern.matchAll(TOKEN)) {
    if (token.startsWith('(')) {
      const names = capturedNames(
        token,
        name,
        groups.filter((group) => group.names.length > 0).length,
      );
      const isOptional = token.endsWith('!');
      current = { names, around: current, isOptional, hasAlternatives: false };
      groups.push(current);
    } else if (token.startsWith(')')) {
      closed(current, token);
      current = current.around ?? root;
    } else {
      current.hasAlternatives ||= token === '|';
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

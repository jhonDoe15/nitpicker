// Glob matching for repository paths, shared by the job selector and the test selector.
function globExpression(glob: string): RegExp {
  const parts = glob.split(/(\*\*\/?|\*|\?)/u).map((part) => {
    if (part.startsWith('**')) {
      return part.endsWith('/') ? '(?:.*/)?' : '.*';
    }
    if (part === '*') {
      return '[^/]*';
    }
    if (part === '?') {
      return '[^/]';
    }
    return part.replaceAll(/[.+^${}()|[\]\\]/gu, '\\$&');
  });
  return new RegExp(`^${parts.join('')}$`, 'u');
}

const expressions = new Map<string, RegExp>();

function expressionOf(glob: string): RegExp {
  const known = expressions.get(glob);
  if (known !== undefined) {
    return known;
  }
  const built = globExpression(glob);
  expressions.set(glob, built);
  return built;
}

export function matchesPaths(file: string, patterns: readonly string[]): boolean {
  let matched = false;
  for (const pattern of patterns) {
    const negated = pattern.startsWith('!');
    if (expressionOf(negated ? pattern.slice(1) : pattern).test(file)) {
      matched = !negated;
    }
  }
  return matched;
}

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

/**
 * Glob matching for repository paths, shared by the job selector and the test selector. The last
 * pattern that matches decides; a pattern that starts with `!` excludes.
 */
export function matchesPaths(file: string, patterns: readonly string[]): boolean {
  let matched = false;
  for (const pattern of patterns) {
    const negated = pattern.startsWith('!');
    if (globExpression(negated ? pattern.slice(1) : pattern).test(file)) {
      matched = !negated;
    }
  }
  return matched;
}

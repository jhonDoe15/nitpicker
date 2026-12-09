const CHECKSTYLE_CHECK =
  /^com\.puppycrawl\.tools\.checkstyle\.checks\.(?:\w+\.)*(\w+?)(?:Check)?(?:#(\w+))?$/u;

export function checkstyleRuleName(source: string): string {
  return source.replace(
    CHECKSTYLE_CHECK,
    (_match, check: string, configured: string | undefined) => configured ?? check,
  );
}

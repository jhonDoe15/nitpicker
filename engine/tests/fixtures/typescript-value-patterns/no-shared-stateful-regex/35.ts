const PATTERNS = { route: /^\/api\//g } as const;
export function isApi(path: string) { return PATTERNS.route.test(path); }
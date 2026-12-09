const ROUTE = /^\/api\//;
export function isApi(path: string) { return ROUTE.test(path); }
const ROUTE = /^\/api\//g;
export function isApi(path: string) { return ROUTE.test(path); }
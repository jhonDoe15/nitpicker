export function f(nodes: ts.Node[], checker: ts.TypeChecker) { for (const node of nodes) { const type = checker.getTypeAtLocation(node); if (!isWanted(type)) continue; use(type); } }
declare function isWanted(t: ts.Type): boolean;
declare function use(t: ts.Type): void;
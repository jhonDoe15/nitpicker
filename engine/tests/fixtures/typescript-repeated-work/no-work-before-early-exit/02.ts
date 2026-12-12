export function f(nodes: ts.Node[], checker: ts.TypeChecker) { for (const node of nodes) { const type = checker.getTypeAtLocation(node); if (!accepts(node)) continue; use(type); } }
declare function accepts(n: ts.Node): boolean;
declare function use(t: ts.Type): void;
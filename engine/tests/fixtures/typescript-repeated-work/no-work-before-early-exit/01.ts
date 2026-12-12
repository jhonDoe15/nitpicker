export function f(node: ts.Node, checker: ts.TypeChecker) { const type = checker.getTypeAtLocation(node); if (!ts.isCallExpression(node)) return; use(type); }
declare function use(t: ts.Type): void;
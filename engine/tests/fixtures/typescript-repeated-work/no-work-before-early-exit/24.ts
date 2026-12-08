export function f(nodes: ts.Node[], checker: ts.TypeChecker) { for (const node of nodes) { const type = checker.getTypeAtLocation(node); if (!ts.isCallExpression(node.getChildAt(0)) || skip) continue; use(type); } }
declare const skip: boolean;
declare function use(t: ts.Type): void;
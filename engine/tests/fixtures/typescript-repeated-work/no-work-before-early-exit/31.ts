export function f(nodes: ts.Node[], program: { checker: ts.TypeChecker }) { nodes.forEach((node) => { const symbol = program.checker.getSymbolAtLocation(node); if (!isNamed(node) || skip) return; use(symbol); }); }
declare const skip: boolean;
declare function isNamed(n: ts.Node): boolean;
declare function use(t: unknown): void;
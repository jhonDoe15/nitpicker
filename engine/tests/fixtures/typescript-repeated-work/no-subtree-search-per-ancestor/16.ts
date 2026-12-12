import ts from "typescript";
export function f(node: ts.Node) { for (let at: ts.Node | undefined = node; at; at = at.parent) { ts.forEachChild(at, (child) => { console.log(child.kind); }); } }
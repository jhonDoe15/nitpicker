import ts from 'typescript';
const wanted = new Set();
const calls = new Map();
export const rule = { create(context) { return { MemberExpression(node) { if (!wantedNames.has(node.property.name)) return; if (wanted.has(services.getSymbolAtLocation(node.property))) report(node); } }; } };
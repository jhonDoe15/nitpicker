import ts from 'typescript';
const wanted = new Set();
const calls = new Map();
export const rule = { create(context) { return { MemberExpression(node) { const type = services.getTypeAtLocation(node.object); if (node.property.name !== 'then') return; } }; } };
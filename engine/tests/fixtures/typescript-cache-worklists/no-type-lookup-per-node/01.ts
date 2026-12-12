import ts from 'typescript';
const wanted = new Set();
const calls = new Map();
for (const node of everyNode(file)) {
      if (ts.isPropertyAccessExpression(node) && wantedNames.has(node.name.text)) {
        const symbol = checker.getSymbolAtLocation(node.name);
        if (symbol && wanted.has(symbol)) record(node);
      }
    }
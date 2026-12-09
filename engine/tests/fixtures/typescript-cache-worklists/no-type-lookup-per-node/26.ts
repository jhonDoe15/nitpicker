import ts from 'typescript';
const wanted = new Set();
const calls = new Map();
ts.forEachChild(file, function walk(node) {
        if (node.kind === ts.SyntaxKind.PropertyAccessExpression) {
          const symbol = checker.getSymbolAtLocation(node.name);
          if (!symbol) return;
          const entry = calls.get(symbol);
          if (entry !== undefined) entry.push(node);
        }
      });
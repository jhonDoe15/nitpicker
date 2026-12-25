export function keysOf(node: Node) { const nodes = map(rows, (each) => each.parent); let keys = []; for (const parent of nodes.slice(1)) { keys = step(keys, parent); } return keys; }
function step(keys: string[], parent: Node) { return [parent.name, ...keys]; }

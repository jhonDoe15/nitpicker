const seen = new Set<string>();

function relation(node: Term): boolean {
  if (isComparison(node)) return comparison(node);
  if (seen.has(node.id)) return false;
  seen.add(node.id);
  return walk(node);
}

function comparison(node: Term): boolean {
  return walk(node.left);
}

function walk(node: Term): boolean {
  return relation(node.left) || relation(node.right);
}

const visited = new Set<string>();

function checked(node: Term): boolean {
  if (visited.has(node.id)) return false;
  visited.add(node.id);
  return step(node);
}

export function open(node: Term): boolean {
  return step(node.left);
}

function step(node: Term): boolean {
  return checked(node.left) || open(node.right);
}

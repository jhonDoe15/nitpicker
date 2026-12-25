export const f = (xs: X[], tree: Tree) => xs.map((x) => tree.root.children.find((n) => n.id === x.id));

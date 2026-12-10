export interface Node { type: string; parent?: Node; deps: Node[] }
export type Expr = Node;

import type { FlowNode } from '../typed/decided-types.mts';

type Fields = Omit<FlowNode, 'kind' | 'children'>;

export function node(kind: string, fields: Fields = {}, ...children: FlowNode[]): FlowNode {
  return { ...fields, kind, children };
}

export const NONE = node('none');

export function local(value: string): FlowNode {
  return node('name', { value, text: value, binding: 'bound' });
}

export function free(value: string): FlowNode {
  return node('name', { value, text: value, binding: 'free' });
}

export function num(value: string): FlowNode {
  return node('literal', { literal: 'number', value, text: value });
}

export function str(value: string): FlowNode {
  return node('literal', { literal: 'string', value, text: `"${value}"` });
}

export function binary(operator: string, left: FlowNode, right: FlowNode): FlowNode {
  const text = `${String(left.text)} ${operator} ${String(right.text)}`;
  return node('binary', { value: operator, text }, left, right);
}

export function call(callee: FlowNode, ...args: FlowNode[]): FlowNode {
  const text = `${String(callee.text)}(${args.map((arg) => String(arg.text)).join(', ')})`;
  return node('call', { text }, callee, ...args);
}

export function member(owner: FlowNode, value: string): FlowNode {
  return node('member', { value, text: `${String(owner.text)}.${value}` }, owner);
}

export function block(...statements: FlowNode[]): FlowNode {
  return node('block', {}, ...statements);
}

export function check(test: FlowNode, start: number): FlowNode {
  return node('if', { start }, test, block(node('return', { start })), NONE);
}

export function functionOf(...statements: FlowNode[]): FlowNode {
  return node('function', {}, NONE, node('parameters'), block(...statements));
}

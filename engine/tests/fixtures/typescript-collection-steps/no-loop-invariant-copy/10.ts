export function f(xs: Row[], lines: string[]) { for (const x of xs) { send([...lines], x); } }
declare function send(lines: string[], x: Row): void;
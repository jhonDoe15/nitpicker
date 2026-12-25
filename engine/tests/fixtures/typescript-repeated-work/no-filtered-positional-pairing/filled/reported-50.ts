export function f(all: number[], text: string) { const cuts = all.filter((at) => text[at] === ","); return [0, ...all].map((cut, index) => [cut, cuts[index]]); }

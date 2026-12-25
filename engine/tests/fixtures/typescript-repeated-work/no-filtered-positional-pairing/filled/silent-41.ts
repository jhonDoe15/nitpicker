export function load(text: string, names: string[]): string[] {
  
  const sources: string[] = [];
  const errors: string[] = [];
  for (const name of names) { const file = parse(name); sources.push(file, file); }
  
  return names.map((name, at) => name + sources[at]);
}

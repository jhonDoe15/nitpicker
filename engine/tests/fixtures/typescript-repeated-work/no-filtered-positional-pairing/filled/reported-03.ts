export function load(text: string, names: string[]): string[] {
  
  const sources: string[] = [];
  const errors: string[] = [];
  for (const name of names) { const file = parse(name); if (file === undefined) { continue; } sources.push(file); }
  
  for (let at = 0; at < names.length; at++) { use(names[at], sources[at]); } return names;
}

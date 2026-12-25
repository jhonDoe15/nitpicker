export function load(text: string, names: string[]): string[] {
  
  const sources: string[] = [];
  const errors: string[] = [];
  for (const name of names) { const file = parse(name); if (file === undefined) { errors.push(name); continue; } sources.push(file); }
  if (errors.length > 0) { fail(errors); }
  for (let at = 0; at < names.length; at++) { use(names[at], sources[at]); } return names;
}

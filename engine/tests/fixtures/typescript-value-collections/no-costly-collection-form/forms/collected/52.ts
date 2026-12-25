export function group() {
  const groups: Group[] = [];
  for (const kind of ['open', 'paid', 'sent']) {
    if (!groups.some((item) => item.kind === kind)) groups.push({ kind });
  }
  return groups;
}
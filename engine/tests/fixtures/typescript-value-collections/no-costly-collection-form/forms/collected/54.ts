export function join(rows: Row[]): Summary[] {
  return rows.reduce((all, { tag, ...row }) => {
    const known = all.find((entry) => entry.id === row.id);
    if (known) known.tags.push(tag);
    else all.push({ id: row.id, tags: [tag] });
    return all;
  }, [] as Summary[]);
}
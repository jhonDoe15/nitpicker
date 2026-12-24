export async function escaped(text: string) {
  return `<p>${await escapeHtml(text)}</p>`;
}

export async function escapedEarlier(text: string) {
  const shown = await escapeHtml(text);
  return `<p>${shown}</p>`;
}

export async function chosen(text: string) {
  return `<p>${await (text ? sanitize(text) : 'none')}</p>`;
}

export async function loaded(id: string) {
  return `<p>${await loadTitle(id)}</p>`;
}

export async function waited(name: Promise<string>) {
  return `<p>${await name}</p>`;
}

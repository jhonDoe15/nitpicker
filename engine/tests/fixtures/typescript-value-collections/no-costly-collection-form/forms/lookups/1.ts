export async function split(ids: string[], load: Load, result: Result) {
  const translations = await load(ids);
  return translations.filter((item) => result.rows.created.some((row) => row.id === item.id));
}
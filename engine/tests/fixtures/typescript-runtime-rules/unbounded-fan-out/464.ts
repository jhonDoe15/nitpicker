export async function upload(form: Record<string, string>) {
  await Promise.all(Object.values(form).map((item) => fetch(item)));
}

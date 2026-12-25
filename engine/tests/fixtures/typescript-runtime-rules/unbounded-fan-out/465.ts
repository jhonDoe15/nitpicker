export async function upload(form: Map<string, string>) {
  await Promise.all(Object.values(form).map((item) => fetch(item)));
}

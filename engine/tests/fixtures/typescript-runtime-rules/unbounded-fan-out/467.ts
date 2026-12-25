export async function upload(form: {}) {
  await Promise.all(Object.values(form).map((item) => fetch(item)));
}

export async function upload(form: any) {
  await Promise.all(Object.values(form).map((item) => fetch(item)));
}

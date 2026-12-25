export async function upload(form: { avatar: string }) {
  await Promise.all(Object.values(form).map((item) => fetch(item)));
}

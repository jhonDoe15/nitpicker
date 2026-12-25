type Form = { avatar: string };
export async function upload(form: Partial<Form> | undefined) {
  await Promise.all(Object.values(form).map((item) => fetch(item)));
}

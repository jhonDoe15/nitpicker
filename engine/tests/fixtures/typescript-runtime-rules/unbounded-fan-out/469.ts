interface Form extends Unknown { avatar: string }
export async function upload(form: Form) {
  await Promise.all(Object.values(form).map((item) => fetch(item)));
}

interface Form {
  avatar: string;
  banner: string;
}
export async function upload(form: Form) {
  await Promise.all(Object.keys(form).map((field) => fetch(form[field])));
}

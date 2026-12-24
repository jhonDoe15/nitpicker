interface Base { id: string } interface Form extends Base {}
export async function upload(form: Form & Base) {
  await Promise.all(Object.values(form).map((item) => fetch(item)));
}

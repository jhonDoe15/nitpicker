import type { Form } from "./form";
import { sendMail } from "./send-mail";

export async function upload(form: Form): Promise<void> {
  await Promise.all(Object.values(form).map((field) => sendMail(field)));
}

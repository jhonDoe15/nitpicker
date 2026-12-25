import { sendMail } from "./send-mail";

export async function both(first: string, second: string): Promise<void> {
  await Promise.all([first, second].map((address) => sendMail(address)));
}

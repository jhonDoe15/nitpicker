import { sendMail } from "./send-mail";

export async function newsletter(addresses: string[]): Promise<void> {
  const pending: Promise<void>[] = [];
  for (const address of addresses) {
    pending.push(sendMail(address));
  }
  await Promise.all(pending);
}

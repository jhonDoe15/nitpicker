import { sendMail } from "./send-mail";

export async function newsletter(addresses: string[]): Promise<void> {
  await Promise.all([
    ...addresses.map((address) => fetch(address)),
    ...addresses.map((address) => sendMail(address)),
  ]);
}

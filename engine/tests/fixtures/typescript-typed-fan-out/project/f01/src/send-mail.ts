export async function sendMail(address: string): Promise<void> {
  await fetch("https://mail.test/send", { method: "POST", body: address, signal: AbortSignal.timeout(5000) });
}

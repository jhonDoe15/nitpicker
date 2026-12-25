export interface Mailer {
  send(address: string): Promise<void>;
}

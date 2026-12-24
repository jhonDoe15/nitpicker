export interface Settings {
  host: string;
  port: number;
  secure: boolean;
  retries: number;
  timeout: number;
  label: string;
}

export type Mode = 'fast' | 'slow' | 'off';

export class Session {
  open(): void {}

  write(text: string): void {
    void text;
  }

  commit(): void {}

  rollback(): void {}
}

export class Account {
  balance = 0;
  frozen = false;

  deposit(amount: number): void {
    this.balance += amount;
  }
}

export class Toolkit {
  private parsed = 0;
  private rendered = 0;

  parseName(text: string): string {
    this.parsed += 1;
    return text.trim();
  }

  parseAge(text: string): number {
    this.parsed += 1;
    return Number(text);
  }

  renderName(name: string): string {
    this.rendered += 1;
    return `<${name}>`;
  }

  renderAge(age: number): string {
    this.rendered += 1;
    return String(age);
  }
}

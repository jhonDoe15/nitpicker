export interface Notifier {
  notify(id: number): Promise<void>;
}

export class Mailer implements Notifier {
  async send(id: number): Promise<void> {
    await fetch(`/mail/${id}`);
  }

  async notify(id: number): Promise<void> {
    void this.send(id); // start: promise
  }
}

export class Pager implements Notifier {
  async notify(id: number): Promise<void> {
    this.page(id).catch(console.error); // start: promise
  }

  private async page(id: number): Promise<void> {
    await fetch(`/page/${id}`);
  }
}

export class Audit {
  async record(id: number): Promise<void> {
    await fetch(`/audit/${id}`);
  }
}

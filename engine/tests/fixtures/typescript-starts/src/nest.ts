declare function OnEvent(event: string): MethodDecorator;

declare class EventEmitter2 {
  emit(event: string, id: number): boolean;
  emitAsync(event: string, id: number): Promise<unknown[]>;
}

export class Listener {
  @OnEvent("order.created")
  async index(id: number): Promise<void> {
    await fetch(`/index/${id}`);
  }
}

export class Orders {
  constructor(private readonly events: EventEmitter2) {}

  create(id: number): void {
    this.events.emit("order.created", id); // start: listener
  }

  async createAndWait(id: number): Promise<void> {
    await this.events.emitAsync("order.created", id);
  }
}

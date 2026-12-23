declare class Bus {
  on(event: string, listener: (id: number) => unknown): void;
  emit(event: string, id: number): boolean;
}

export const bus = new Bus();
export const other = new Bus();

bus.on("saved", async (id) => {
  await fetch(`/index/${id}`);
});
bus.on("read", (id) => console.log(id));

export function emits(): void {
  bus.emit("saved", 1); // start: listener
  bus.emit("read", 1);
  bus.emit("unknown", 1);
  other.emit("saved", 1);
}

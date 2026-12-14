import { useEffect } from "react";

export function Delayed({ items }: { items: string[] }) {
  useEffect(() => {
    const id = setTimeout(() => {}, 1000);
    setTimeout(() => {}, 1000);
    const timers: Record<string, number> = {};
    timers.a = window.setTimeout(() => {}, 5);
    timers["b"] = setTimeout(() => {}, 5);
    const [first] = [setTimeout(() => {}, 1)];
    items.forEach((item) => {
      const t = setTimeout(() => item, 1);
    });
    return () => {
      clearTimeout(id);
      clearTimeout(timers.a);
      clearTimeout(timers["b"]);
      items.forEach((item) => clearTimeout(item));
    };
  }, [items]);
  return null;
}

import { useEffect, useRef } from "react";

export function Seen({ items }: { items: Element[] }) {
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const io = new IntersectionObserver(() => {});
    io.observe(ref.current as Element);
    return () => io.unobserve(ref.current as Element);
  }, []);
  useEffect(() => {
    const io = new IntersectionObserver(() => {});
    items.forEach((item) => io.observe(item));
    return () => io.disconnect();
  }, [items]);
  useEffect(() => {
    const io = new IntersectionObserver(() => {});
    items.forEach((item) => io.observe(item));
  }, [items]);
  useEffect(() => {
    new IntersectionObserver(() => {}).observe(document.body);
    const watcher = new window.IntersectionObserver(() => {});
    watcher.observe(document.body);
  });
  return <div ref={ref} />;
}

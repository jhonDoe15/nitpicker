import { useEffect, useRef } from "react";

export function Panels({ panels }: { panels: HTMLElement[] }) {
  const head = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const kept = new ResizeObserver(() => {});
    kept.observe(head.current!);
    kept.observe(document.body);
    return () => kept.unobserve(head.current!);
  }, []);
  useEffect(() => {
    const looped = new ResizeObserver(() => {});
    panels.forEach((panel) => looped.observe(panel));
  }, [panels]);
  useEffect(() => {
    const guarded = new ResizeObserver(() => {});
    if (head.current) guarded.observe(head.current);
    return () => guarded.disconnect();
  }, []);
  useEffect(() => {
    const self = new ResizeObserver(() => self.disconnect());
    self.observe(document.body);
  }, []);
  useEffect(() => {
    const plain = new ResizeObserver(() => {});
    plain.observe(document.documentElement);
  }, []);
  return <div ref={head} />;
}

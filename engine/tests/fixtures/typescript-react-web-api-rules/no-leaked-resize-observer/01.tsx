import { useEffect, useRef } from "react";

export function Sized() {
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const observer = new ResizeObserver(() => {});
    observer.observe(ref.current!);
    return () => observer.disconnect();
  }, []);
  useEffect(() => {
    const observer = new ResizeObserver(() => {});
    observer.observe(document.body);
    observer.observe(ref.current!);
    return () => observer.unobserve(document.body);
  }, []);
  useEffect(() => {
    new ResizeObserver(() => {});
    const observer = new ResizeObserver((entries) => {
      observer.disconnect();
    });
    for (const el of [document.body]) {
      observer.observe(el);
    }
  }, []);
  useEffect(() => {
    const observer = new ResizeObserver(() => {});
    if (ref.current) observer.observe(ref.current);
    return () => {};
  });
  return <div ref={ref} />;
}

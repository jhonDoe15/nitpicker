import { useEffect, useRef, useState } from 'react';

export function Panel({ id, value }: { id: string; value: string }) {
  const ref = useRef<HTMLDivElement>(null);
  const [width, setWidth] = useState(0);
  const [ready, setReady] = useState(false);
  const [copy, setCopy] = useState(value);
  const [open, setOpen] = useState(true);
  const [stored, setStored] = useState('');
  useEffect(() => {
    setWidth(ref.current?.getBoundingClientRect().width ?? 0);
  }, [id]);
  useEffect(() => {
    startRequest(id);
    setReady(true);
  }, [id]);
  useEffect(() => {
    const timer = setTimeout(() => undefined, 100);
    setReady(false);
    return () => clearTimeout(timer);
  }, [id]);
  useEffect(() => {
    setCopy(value);
  }, [value]);
  useEffect(() => {
    setOpen(false);
  }, [id]);
  useEffect(() => {
    setStored(window.sessionStorage.getItem(id) ?? '');
  }, [id]);
  useEffect(() => {
    format(value);
    setCopy(value.trim());
  }, [value]);
  return <div ref={ref}>{width}{String(ready)}{copy}{String(open)}{stored}</div>;
}

import { useEffect, useLayoutEffect, useRef, useState } from 'react';

type Props = {
  id: string;
  onSize(height: number): void;
  onLoaded(data: unknown): void;
  onStats(stats: unknown): void;
  onSave(form: unknown): void;
  registerSaveAction(handler: () => void): () => void;
};

export function Row({ id, onSize, onLoaded, onStats, onSave, registerSaveAction }: Props) {
  const ref = useRef<HTMLDivElement>(null);
  const { data } = useQuery(id);
  const [stats, setStats] = useState<unknown>(null);
  const [submitted, setSubmitted] = useState(false);
  const [form] = useState({});
  useEffect(() => {
    fetch(id).then((response) => setStats(response));
  }, [id]);
  useLayoutEffect(() => {
    onSize(ref.current?.getBoundingClientRect().height ?? 0);
  }, [onSize]);
  useEffect(() => {
    if (data) onLoaded(data);
  }, [data, onLoaded]);
  useEffect(() => {
    if (stats !== null) {
      onStats(stats);
    }
  }, [stats, onStats]);
  useEffect(() => registerSaveAction(() => undefined), [registerSaveAction]);
  useEffect(() => {
    if (submitted) onSave(form);
  }, [submitted, form, onSave]);
  useEffect(() => {
    onSave({ data: id });
  }, [id, onSave]);
  return <div ref={ref} onClick={() => setSubmitted(true)} />;
}

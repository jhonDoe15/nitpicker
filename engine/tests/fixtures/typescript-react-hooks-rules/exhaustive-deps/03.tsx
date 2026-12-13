import { useCallback, useEffect, useRef, useState } from 'react';

export function Form({ onChange, value }: { onChange: (value: string) => void; value?: { text?: string } }) {
  const [text, setText] = useState('');
  const [count, setCount] = useState(0);
  const node = useRef<HTMLDivElement>(null);
  const submit = () => onChange(text);
  useEffect(() => {
    setCount(count + 1);
  }, []);
  useEffect(() => {
    onChange(value?.text ?? '');
  }, []);
  useEffect(() => {
    return () => {
      node.current?.blur();
    };
  }, []);
  useEffect(() => {
    submit();
  }, [submit]);
  const reset = useCallback(() => setText(count ? '' : text), []);
  return [reset, node];
}

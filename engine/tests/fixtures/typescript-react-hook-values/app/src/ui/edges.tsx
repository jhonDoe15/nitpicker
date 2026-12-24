import { useEffect, useState } from 'react';
import { useCast, useGiven, useHidden, useListed, useShadowed } from '../hooks/barrel';
import useOwn from '../hooks/own-default';

export function Edges({ enabled }: { enabled: boolean }) {
  const [found, setFound] = useState<unknown>();
  const cast = useCast();
  const listed = useListed();
  const own = useOwn();
  const hidden = useHidden();
  const shadowed = useShadowed(enabled);
  const given = useGiven(Object);
  let moved = useCast();
  moved = hidden;

  useEffect(() => {
    if (enabled) {
      fetch('/api');
    }
    history.pushState(null, '');
  }, [cast, listed, own, hidden, shadowed, given, moved]);

  useEffect(() => {
    previous.current = () => setFound(cast);
  }, [cast]);

  return <div>{String(found)}</div>;
}

export function Given({ useCast }: { useCast: () => object }) {
  const cast = useCast();
  useEffect(() => {
    fetch('/api');
  }, [cast]);
  return null;
}

const previous: { current: unknown } = { current: null };

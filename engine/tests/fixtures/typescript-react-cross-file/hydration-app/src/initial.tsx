import { useMemo, useState } from 'react';

export function Viewport() {
  const [wide] = useState(() => typeof window !== 'undefined' && window.innerWidth > 600);
  const [width] = useState(() => {
    if (typeof window !== 'undefined') {
      return window.innerWidth;
    }
    return 0;
  });
  const stored = useMemo(() => (typeof localStorage === 'undefined' ? null : localStorage.getItem('key')), []);
  const [hidden] = useState(typeof document !== 'undefined');
  return (
    <div title={String(width)}>
      <p>{wide ? 'wide' : 'narrow'}</p>
      <p suppressHydrationWarning>{stored}</p>
      <p onClick={() => hidden}>{String(hidden)}</p>
    </div>
  );
}

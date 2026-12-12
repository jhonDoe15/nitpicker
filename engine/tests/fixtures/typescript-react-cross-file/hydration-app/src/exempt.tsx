import { createPortal } from 'react-dom';

export function Exempt({ children }: { children: unknown }) {
  return (
    <div>
      {typeof document !== 'undefined' && createPortal(<span />, document.body)}
      {typeof window !== 'undefined' ? null : false}
      <p suppressHydrationWarning>{typeof window !== 'undefined' ? 'a' : 'b'}</p>
      {typeof window !== 'undefined' ? <a>{typeof document !== 'undefined' ? 'x' : 'y'}</a> : <b />}
      {children}
    </div>
  );
}

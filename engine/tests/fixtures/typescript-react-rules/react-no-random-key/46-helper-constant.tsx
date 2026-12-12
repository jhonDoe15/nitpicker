import { genId } from './ids';

export function Row() {
  const id = genId();
  const stamp = new Date();
  return (
    <div>
      <li key={id} />
      <li key={stamp} />
    </div>
  );
}

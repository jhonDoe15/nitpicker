import { useEffect, useRef } from "react";

export function Clock() {
  const ref = useRef<number>();
  useEffect(() => {
    const id = setInterval(() => {}, 1000);
    setInterval(() => {}, 1000);
    ref.current = window.setInterval(() => {}, 5);
    const other = setInterval(() => {}, 5);
    let late;
    late = setInterval(() => {}, 1);
    return () => {
      clearInterval(id);
      window.clearInterval(ref.current);
      clearInterval(late as number);
    };
  }, []);
  useEffect(() => () => setInterval(() => {}, 1));
  useEffect(() => {
    if (Math.random()) {
      const inner = setInterval(() => {}, 2);
    }
  });
  return null;
}

class Ticker {
  tick = setInterval(() => {}, 1);
}

export default setInterval(() => {}, 3);

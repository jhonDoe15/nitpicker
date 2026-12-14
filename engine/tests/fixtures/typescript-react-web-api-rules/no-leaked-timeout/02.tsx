import { useEffect } from "react";

export class Banner {
  timer = 0;
  componentDidMount() {
    useEffect(() => {
      this.timer = window.setTimeout(() => {}, 5);
      const later = () => setTimeout(() => {}, 5);
      return () => {
        clearTimeout(this.timer);
      };
    });
  }
}

export function useLater(callback: () => void) {
  useEffect(() => {
    let handle: ReturnType<typeof setTimeout> | undefined;
    handle = setTimeout(callback, 10);
    return () => {
      if (handle) clearTimeout(handle);
    };
  }, [callback]);
}

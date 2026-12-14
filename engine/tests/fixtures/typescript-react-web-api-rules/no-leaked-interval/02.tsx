import { useEffect } from "react";

const timers = { poll: 0 };

export function usePoll(callback: () => void) {
  useEffect(() => {
    timers.poll = window.setInterval(callback, 1000);
    timers["other"] = window.setInterval(callback, 1000);
    return () => {
      clearInterval(timers["poll"]);
      clearInterval(timers.other);
    };
  }, [callback]);
}

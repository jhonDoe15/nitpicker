import { useEffect } from "react";
const native = require("react-native");
const { Keyboard } = native;

export function useKeys(events: string[], fn: (event: Event) => void, signal?: AbortSignal) {
  useEffect(() => {
    Keyboard.addEventListener("keyboardDidShow", fn);
    window.addEventListener("keyup", fn, { signal });
    for (const name of events) {
      window.addEventListener(name, fn);
    }
    events.forEach((name) => document.addEventListener(name, fn));
    window.addEventListener("wheel", fn, { capture: true });
    window.addEventListener(1n as any, fn);
    return () => {
      for (const name of events) {
        window.removeEventListener(name, fn);
      }
      events.forEach((name) => document.removeEventListener(name, fn));
      window.removeEventListener("wheel", fn);
      window.removeEventListener(0x1n as any, fn);
    };
  }, [events, fn, signal]);
}

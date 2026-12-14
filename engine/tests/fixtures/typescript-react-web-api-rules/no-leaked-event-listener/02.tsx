import React from "react";

const EVENT = "resize";
const options = { capture: true, passive: true };
const other = options;

export function useWindow(name: string, fn: () => void) {
  React.useEffect(() => {
    window.addEventListener(name, fn, options);
    window.addEventListener(EVENT, fn);
    window.addEventListener(`a${name}`, fn, other);
    addEventListener("load", fn);
    return () => {
      window.removeEventListener(name, fn, options);
      window.removeEventListener("resize", fn);
      window.removeEventListener(`a${name}`, fn, true);
      removeEventListener("load", fn);
    };
  }, [name, fn]);
  useEffect(function setup() {
    for (const el of document.querySelectorAll("a")) {
      el.addEventListener("click", fn);
    }
    return function cleanup() {
      for (const el of document.querySelectorAll("a")) {
        el.removeEventListener("click", fn);
      }
    };
  });
  useCustomEffect(() => {
    const parent = { el: window };
    parent.el.addEventListener("x", fn, { capture: !!1, signal: undefined });
    return () => parent.el.removeEventListener("x", fn, { capture: true });
  });
}

declare function useEffect(fn: () => unknown): void;
declare function useCustomEffect(fn: () => unknown): void;

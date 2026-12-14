import { useEffect, useLayoutEffect } from "react";
import { BackHandler } from "react-native";
import * as RN from "react-native";

export function Resizing({ target }: { target: HTMLElement }) {
  useEffect(() => {
    const onResize = () => {};
    window.addEventListener("resize", onResize);
    window.addEventListener("scroll", () => {});
    document.addEventListener("keydown", onResize, { capture: true });
    target.addEventListener("click", onResize, true);
    BackHandler.addEventListener("hardwareBackPress", onResize);
    RN.addEventListener("x", onResize);
    return () => {
      window.removeEventListener("resize", onResize);
      document.removeEventListener("keydown", onResize, { capture: false });
      target.removeEventListener("click", onResize, true);
    };
  }, [target]);
  useLayoutEffect(() => {
    const controller = new AbortController();
    window.addEventListener("focus", () => {}, { signal: controller.signal });
    window.addEventListener("blur", handler, { signal });
    return () => controller.abort();
  });
  return null;
}

const handler = () => {};
const signal = AbortSignal.timeout(1);

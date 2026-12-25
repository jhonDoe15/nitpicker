import { useEffect } from "react";
export function Shop({ url }) {
  useEffect(() => {
    void fetch(url);
  }, [url]);
  return null;
}

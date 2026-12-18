import { useEffect } from "react";

export function useVisible(nodes: Element[], root: Element) {
  useEffect(() => {
    const watcher = new IntersectionObserver(() => {}, { root });
    for (const node of nodes) watcher.observe(node);
    return () => {
      for (const node of nodes) watcher.unobserve(node);
    };
  }, [nodes, root]);
  useEffect(() => {
    const single = new IntersectionObserver(() => {});
    single.observe(root);
    return () => single.unobserve(root);
  }, [root]);
  useEffect(() => {
    const other = new IntersectionObserver(() => {});
    other.observe(root);
    return () => other.unobserve(nodes[0]);
  }, [root]);
}

export function useRefs(ref: { current: HTMLElement }) {
  ref.current.style.color = 'red';
  document.getElementById('x')!.textContent = 'x';
}

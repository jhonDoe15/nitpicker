export function Fade({ panel }: { panel: HTMLElement }) {
  const floating = useFloating({
    middleware: [
      size({
        apply({ elements }) {
          elements.floating.style.maxHeight = '200px';
        },
      }),
    ],
  });
  panel.classList.add('open');
  document.querySelector('#toast')!.classList.add('open');
  const toast = document.getElementById('x');
  toast!.style.color = 'red';
  return (
    <>
      <Transition
        onEnter={(node: HTMLElement) => {
          node.style.transition = 'opacity 150ms';
        }}
      />
      <div
        ref={(node) => {
          if (node) node.classList.add('ready');
        }}
        data-floating={floating}
      />
    </>
  );
}

function hide(element: HTMLElement) {
  element.innerHTML = '';
}

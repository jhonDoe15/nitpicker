const inputRef = { current: null as HTMLInputElement | null };
const focusInput = () => inputRef.current?.focus();
function stop(event: { stopPropagation(): void; preventDefault(): void }) {
  event.stopPropagation();
  event.preventDefault();
}
const save = () => undefined;
<div onClick={(event) => event.stopPropagation()}><span /></div>;
<div onClick={() => inputRef.current?.focus()}><input ref={inputRef} /></div>;
<div onClick={focusInput}><input /></div>;
<div onClick={stop} onKeyDown={stop}><input /></div>;
<div onClick={() => save()}>Save</div>;
<div onClick={(event) => { event.stopPropagation(); save(); }}>Save</div>;
<div onClick={() => inputRef.current?.focus()} onMouseDown={() => save()}><input /></div>;
<div onClick={() => { inputRef.current?.focus(); inputRef.current?.focus(); }}><input /></div>;

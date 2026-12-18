declare const label: string;
declare const ready: boolean;
declare const Input: (props: { placeholder: string }) => null;
declare const Trans: (props: { children: string }) => null;

export function Form() {
  return (
    <form title="Profile form">
      <label aria-label="First name">Name</label>
      <input placeholder="Type here" data-hint="Not checked" />
      <Input placeholder="Custom input" />
      <img alt="Profile photo" src="photo.png" />
      <span>{'Quoted text'}</span>
      <span>{ready ? 'Ready' : label}</span>
      <span>{`Template text`}</span>
      <span>{'Hello ' + label}</span>
      <span>{label || 'Fallback'}</span>
      <span>&nbsp;</span>
      <span>42 %</span>
      <code>npm install</code>
      <pre>{'raw output'}</pre>
      <span title={`Tooltip`}>{''}</span>
      <Trans>Library text</Trans>
      <span>&copy; Acme</span>
    </form>
  );
}

function CopyButton() {
  const [copied, setCopied] = useState(false);
  const onCopy = () => { setCopied(true); const id = setTimeout(() => setCopied(false), 2000); ref.current = id; };
  return <button onClick={onCopy}>copy</button>;
}
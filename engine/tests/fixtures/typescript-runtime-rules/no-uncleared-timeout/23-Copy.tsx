function CopyButton() {
  const [copied, setCopied] = useState(false);
  const onCopy = () => { copy(text); setCopied(true); setTimeout(() => setCopied(false), 2000); };
  return <button onClick={onCopy}>copy</button>;
}
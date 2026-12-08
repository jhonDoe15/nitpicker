function CopyButton() {
  const [copied, setCopied] = useState(false);
  const onCopy = () => { setTimeout(() => log(1), 2000); };
  return <button onClick={onCopy}>copy</button>;
}
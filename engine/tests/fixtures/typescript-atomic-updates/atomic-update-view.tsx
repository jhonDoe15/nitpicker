declare function load(): Promise<number>;
let rendered = <div />;

export async function render() {
  rendered = <span>{rendered}{await load()}</span>;
  rendered = (await load(), rendered);
}

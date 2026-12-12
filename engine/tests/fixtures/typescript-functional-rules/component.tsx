let count = 0;
export class Widget {
  render() {
    return <div onClick={() => this.click()}>{count}</div>;
  }
  click() {
    count += 1;
  }
}

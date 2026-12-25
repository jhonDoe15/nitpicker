export class View<P> {
  private Part: (props: P) => string;
  private Idle: (props: P) => string;
  private given: P;
  constructor(part: (props: P) => string, given: P) {
    this.Part = part;
    this.Idle = part;
    this.given = given;
  }
  render() {
    return <this.Part {...this.given} />;
  }
}

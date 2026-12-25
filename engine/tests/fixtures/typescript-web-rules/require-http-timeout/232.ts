import https from "node:https";
const read = (res) => res.resume();
export class Client {
  send(url: string) {
    this.req = https.get(url, read);
  }
  again(url: string) {
    this.req = https.get(url, read);
  }
  stop() {
    this.req.destroy();
  }
}

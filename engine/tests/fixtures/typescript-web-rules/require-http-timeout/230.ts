import https from "node:https";
const read = (res) => res.resume();
export class Client {
  send(url: string) {
    this.req = https.get(url, read);
  }
  
}
export class Other {
  stop() {
    this.req.destroy();
  }
}

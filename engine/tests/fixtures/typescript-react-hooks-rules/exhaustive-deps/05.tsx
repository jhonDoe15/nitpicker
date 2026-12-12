import { useEffect } from 'react';

export class Holder {
  #secret = 1;
  use() {
    const self = this;
    useEffect(() => {
      console.log(self.#secret);
    }, []);
  }
}

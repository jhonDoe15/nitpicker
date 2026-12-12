class A { close() {} [Symbol.toString]() { for (;;) { setTimeout(() => this.x(), 100); } } }

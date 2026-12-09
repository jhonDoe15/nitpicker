declare function open(): void;
class A { #conn: any; f() { if (this.#conn == null) { open(); } return this.#conn.query(); } }

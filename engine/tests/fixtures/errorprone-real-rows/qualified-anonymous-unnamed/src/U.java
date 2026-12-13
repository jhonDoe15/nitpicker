abstract class UBase<R> {
	class Inner implements Runnable {
		public void run() {
		}
	}
}

class USub extends UBase<String> {
}

class U {
	void run(USub sub, UBase<String> base) {
		Runnable a = sub.new Inner() {
		};
		Runnable b = base.new Inner() {
		};
	}
}

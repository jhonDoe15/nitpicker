package nc;

abstract class Base<R> {
	class Inner implements Runnable {
		Inner(int x) {
		}

		public void run() {
		}
	}
}

class T {
	private abstract class Sub extends Base<String> {
	}

	private class Concrete extends Sub {
	}

	void other(Base<String> base) {
		Runnable c = base.new Inner(3) {
		};
	}

	void run() {
		final Sub sub = new Concrete();
		Base.Inner a = sub.new Inner(1) {
			@Override
			public void run() {
			}
		};
	}
}

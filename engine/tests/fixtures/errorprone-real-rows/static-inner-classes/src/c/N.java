package c;

class N {
	class Updater {
		int x;

		public class InProgress {
			int y;
		}

		int get() {
			return x;
		}
	}

	static class Holder {
		class Inner {
		}
	}

	void local() {
		class Local {
			class Deep {
			}
		}
	}
}

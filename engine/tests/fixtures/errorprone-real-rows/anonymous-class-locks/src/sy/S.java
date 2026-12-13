package sy;

import java.util.HashMap;
import java.util.Map;
import java.util.function.Supplier;

class S {
	interface Store {
		void put(String k);

		void init();
	}

	static class Position {
		static Position empty() {
			return new Position();
		}
	}

	Supplier<Store> supplier() {
		return new Supplier<Store>() {
			@Override
			public Store get() {
				return new Store() {
					private final Map<String, String> map = new HashMap<>();
					private Position position;

					@Override
					public void put(String k) {
						synchronized (position) {
							map.put(k, k);
						}
					}

					@Override
					public void init() {
						this.position = Position.empty();
					}
				};
			}
		};
	}

	Store direct() {
		return new Store() {
			private Position position;

			@Override
			public void put(String k) {
				synchronized (position) {
				}
			}

			@Override
			public void init() {
				this.position = Position.empty();
			}
		};
	}
}
class S2 {
	void m() {
		class Local {
			private Object lock;

			void run() {
				synchronized (lock) {
				}
			}
		}
	}

	private Object top;

	void n() {
		synchronized (top) {
		}
	}
}

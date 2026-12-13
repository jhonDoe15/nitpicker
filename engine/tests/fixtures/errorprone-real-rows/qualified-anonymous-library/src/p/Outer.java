package p;
public class Outer {
	private abstract class TestAction extends Base<String, Integer> {
	}
	private class Single extends TestAction {
	}
	void m() {
		final TestAction single = new Single();
		Runnable r = () -> {
			@SuppressWarnings("rawtypes")
			Base.AsyncAction a = single.new AsyncAction("x", null) {
				@Override
				protected void doRun() {}
			};
		};
	}
}

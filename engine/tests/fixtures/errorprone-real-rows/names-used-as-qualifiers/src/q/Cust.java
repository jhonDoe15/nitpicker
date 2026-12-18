package q;

import java.util.function.Consumer;
import java.util.function.Predicate;
import q.Props.Accesslog;

class Cust {
	void run(Accesslog log) {
		when(Props.Accesslog::isEnabled);
		to((accesslog) -> use(accesslog));
	}

	void when(Predicate<Props.Accesslog> p) {
	}

	void to(Consumer<Props.Accesslog> c) {
	}

	private void use(Props.Accesslog properties) {
	}
}

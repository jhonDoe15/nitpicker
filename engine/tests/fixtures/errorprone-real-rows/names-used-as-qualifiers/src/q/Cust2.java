package q;

import java.util.function.Consumer;
import q.Props.Accesslog;

class Cust2 {
	void run() {
		to((accesslog) -> use(accesslog));
	}

	void to(Consumer<Props.Accesslog> c) {
	}

	private void use(Props.Accesslog properties) {
	}
}

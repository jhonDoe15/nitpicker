package v;

import java.io.File;
import java.util.List;
import java.util.function.Consumer;

class A {
	private List<File> jars() {
		return /**/ null;
	}

	private List<File> jars2() {
		return /* why */ null;
	}

	void run(Consumer<String> c, String s) {
	}

	String use() {
		StringBuilder output = new StringBuilder();
		run(output::append, "x");
		return output.toString();
	}

	String plain() {
		StringBuilder output = new StringBuilder();
		output.append("x");
		return output.toString();
	}
}

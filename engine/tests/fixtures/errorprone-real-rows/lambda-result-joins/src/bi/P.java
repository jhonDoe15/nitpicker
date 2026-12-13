package bi;

import java.nio.file.Path;
import java.util.Arrays;
import java.util.List;
import java.util.Objects;
import java.util.Set;
import java.util.stream.Collectors;
import java.util.stream.Stream;

class P {
	static class Config {
		List<Element> elements;
	}

	static class Element {
		List<Location> locations;
	}

	static class Location {
		Path path;
	}

	static Set<Path> locations(Object[] args) {
		return Arrays.stream(args)
			.flatMap(obj -> {
				if (obj instanceof Config) {
					return ((Config) obj).elements.stream();
				} else {
					return Stream.of(obj);
				}
			})
			.flatMap(obj -> {
				if (obj instanceof Element) {
					return ((Element) obj).locations.stream();
				} else {
					return Stream.of(obj);
				}
			})
			.map(obj -> {
				if (obj instanceof Location) {
					return ((Location) obj).path;
				} else {
					return null;
				}
			})
			.filter(Objects::nonNull)
			.collect(Collectors.toSet());
	}
}

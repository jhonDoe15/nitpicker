package x;

import org.jspecify.annotations.Nullable;

class D {
	enum Kind { A }

	private final long lastModified;

	D(Kind kind, byte @Nullable [] contents) {
		this(kind, 0, contents);
	}

	D(Kind kind, long lastModified, byte @Nullable [] contents) {
		this.lastModified = lastModified;
	}

	String buildUrl(String path, Object @Nullable ... params) {
		return path;
	}

	String buildUrl(Kind feature, String path, Object @Nullable ... params) {
		return path;
	}

	String getSsl(String clientAuth, String keyPassword, String keyStore, String @Nullable [] supportedProtocols) {
		return "";
	}

	String getSsl(String keyStore, String clientAuth, String @Nullable [] supportedProtocols, String keyPassword, int x) {
		return "";
	}
}

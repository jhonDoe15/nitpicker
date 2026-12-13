package s;

import java.util.ArrayList;
import java.util.List;

class J {
	List<String> a(String emailDomain) {
		List<String> domainPatterns = new ArrayList<>();
		String[] parts = emailDomain.split("\\.");
		domainPatterns.add("*." + emailDomain);
		for (int i = 1; i < parts.length - 1; i++) {
			String parentDomain = String.join(".", java.util.Arrays.copyOfRange(parts, i, parts.length));
			domainPatterns.add(parentDomain);
		}
		return domainPatterns;
	}

	List<String> b(String emailDomain) {
		List<String> domainPatterns = new ArrayList<>();
		String[] parts = emailDomain.split("\\.");
		for (int i = 1; i < parts.length - 1; i++) {
			String parentDomain = String.join(".", java.util.Arrays.asList(parts));
			domainPatterns.add(parentDomain);
		}
		return domainPatterns;
	}
}

package p;

public class Filter {
    private final String regex;
    private final String includePattern;

    Filter(String regex, String includePattern) {
        this.regex = regex;
        this.includePattern = includePattern;
    }

    boolean allow(String topic) {
        return topic.matches(regex) || topic.matches(this.includePattern);
    }

    String strip(String text, String separator) {
        return text.replaceAll("\\" + separator + "$", "");
    }

    String[] split(String text, String separator) {
        return text.split(separator);
    }

    String evenBackslashes(String text, String separator) {
        return text.replaceAll("\\\\" + separator, "");
    }
}

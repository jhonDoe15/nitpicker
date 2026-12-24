package p;

import java.util.regex.Pattern;

class Patterns {
    private final String regex;
    private final String topicPattern;

    Patterns(String regex, String topicPattern) {
        this.regex = regex;
        this.topicPattern = topicPattern;
    }

    boolean whole(String topic, String includeExpression) {
        return topic.matches(regex) || topic.matches(this.topicPattern) || topic.matches(includeExpression);
    }

    String[] split(String text, String separator, String patternName) {
        text.matches("a" + patternName); // reported
        text.matches(patternName); // reported
        return text.split(separator); // reported
    }
}

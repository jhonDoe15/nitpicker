package p;

import java.util.regex.Pattern;

public class Regexes {
    static final String WORDS = "([a-zA-Z]+)*";
    static final Pattern STATIC = Pattern.compile("([a]+)+");
    final Pattern field = Pattern.compile("([b]+)+");

    // Reported: a repeated class inside a repeated group.
    void reported(String text) {
        Pattern.compile(WORDS);
        Pattern.compile("^(([a-z])+.)+[A-Z]([a-z])+$");
        Pattern.compile("([^a]+)+");
        Pattern.compile("([a]?)+");
        Pattern.compile("([a]+)?");
        Pattern.compile("(x[a]+)+");
        Pattern.compile("(?:[a]+)+");
        Pattern.compile("(\\[a]+)+");
        Pattern.compile("([\\]]+)+");
        Pattern.compile("[a]+)+");
        Pattern.compile("([a]+|b)+");
        Pattern.compile("[)]([a-z]+)+");
        Pattern.compile("(\"[a]+)+");
        Pattern.compile("([a]+)+\t\n");
        text.matches("([a]+)+");
        String local = "([a]+)+";
        text.matches(
            local);
        Pattern.compile(
            "([a]+)+");
        Pattern.compile("([a]+)+").matcher(text); Pattern.compile("([a]+)+");
        Runnable later = () -> Pattern.compile("([a]+)+");
    }

    // Not reported: no class, an unrepeated class or group, braces, other calls, or no constant.
    void quiet(String text, String unknown, boolean flag) {
        Pattern.compile("(a+)+");
        Pattern.compile("(\\d+)+");
        Pattern.compile("([a])+");
        Pattern.compile("([a]+)");
        Pattern.compile("[a]+[b]+");
        Pattern.compile("([a]{2})+");
        Pattern.compile("([a]+){2}");
        Pattern.compile("([a]+){1,}");
        Pattern.compile("((a)+)+");
        Pattern.compile("([a]+\\)+");
        Pattern.compile("[a-z]*\\)*");
        Pattern.compile("([a]+)+", Pattern.CASE_INSENSITIVE);
        Pattern.matches("([a]+)+", text);
        text.replaceAll("([a]+)+", "");
        text.replaceFirst("([a]+)+", "");
        text.split("([a]+)+");
        Pattern.compile(unknown);
        Pattern.compile(flag ? "([a]+)+" : "x");
    }
}

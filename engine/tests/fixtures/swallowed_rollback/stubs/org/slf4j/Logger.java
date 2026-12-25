package org.slf4j;

public interface Logger {
    void debug(String text, Object... values);

    void info(String text, Object... values);

    void warn(String text, Object... values);

    void error(String text, Object... values);
}

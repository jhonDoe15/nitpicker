package org.slf4j;

public interface Logger {
    boolean isDebugEnabled();
    void debug(String text);
    void debug(String text, Object value);
    void info(String text);
    void info(String text, Object value);
    void info(String text, Object value, Object other);
    void info(String text, Object... values);
    void info(String text, Throwable cause);
    void info(Marker marker, String text);
    void warn(String text);
    void warn(String text, Object value);
    void warn(String text, Throwable cause);
    void error(String text, Object value, Object other);
    void error(String text, Object... values);
    void error(String text, Throwable cause);
}

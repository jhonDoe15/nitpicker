package javax.servlet.http;

public interface HttpSession {
    void setAttribute(String name, Object value);

    void putValue(String name, Object value);
}

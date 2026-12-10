package javax.servlet.http;

public interface HttpServletResponse extends javax.servlet.ServletResponse {
    void addCookie(Cookie cookie);
    void sendError(int code, String message) throws java.io.IOException;
    void setHeader(String name, String value);
    void addHeader(String name, String value);
    void setIntHeader(String name, int value);
    void setStatus(int code, String message);
}

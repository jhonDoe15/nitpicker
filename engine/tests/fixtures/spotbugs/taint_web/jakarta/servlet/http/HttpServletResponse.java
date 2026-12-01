package jakarta.servlet.http;

public interface HttpServletResponse extends jakarta.servlet.ServletResponse {
    void addCookie(Cookie cookie);
    boolean containsHeader(String name);
    String encodeURL(String url);
    String encodeRedirectURL(String url);
    void sendError(int code) throws java.io.IOException;
    void sendError(int code, String message) throws java.io.IOException;
    void sendRedirect(String location) throws java.io.IOException;
    void setDateHeader(String name, long date);
    void addDateHeader(String name, long date);
    void setHeader(String name, String value);
    void addHeader(String name, String value);
    void setIntHeader(String name, int value);
    void addIntHeader(String name, int value);
    void setStatus(int code);
    String getHeader(String name);
}

package jakarta.servlet.http;

public class HttpServletResponseWrapper implements HttpServletResponse {
    public void setContentType(String type) {}
    public void addCookie(Cookie cookie) {}
    public boolean containsHeader(String name) { return false; }
    public String encodeURL(String url) { return url; }
    public String encodeRedirectURL(String url) { return url; }
    public void sendError(int code) {}
    public void sendError(int code, String message) {}
    public void sendRedirect(String location) {}
    public void setDateHeader(String name, long date) {}
    public void addDateHeader(String name, long date) {}
    public void setHeader(String name, String value) {}
    public void addHeader(String name, String value) {}
    public void setIntHeader(String name, int value) {}
    public void addIntHeader(String name, int value) {}
    public void setStatus(int code) {}
    public String getHeader(String name) { return null; }
}

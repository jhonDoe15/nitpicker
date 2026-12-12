package p;

import javax.servlet.http.Cookie;
import javax.servlet.http.HttpServletRequest;
import javax.servlet.http.HttpServletResponse;
import javax.servlet.http.HttpServletResponseWrapper;
import org.owasp.encoder.Encode;

public class Split {
    // Headers and cookies: 2 for a tainted value in the name or the value, nothing for an unknown one.
    void headers(HttpServletRequest req, HttpServletResponse resp, String unknown) {
        resp.setHeader("X", req.getParameter("a"));
        resp.addHeader("X", req.getParameter("a"));
        resp.setHeader("X", unknown);
        resp.setHeader(req.getParameter("a"), "v");
        resp.setHeader("Location", req.getParameter("a"));
        resp.setHeader("X", req.getHeader("h"));
        resp.setIntHeader("X", 1);
        resp.addCookie(new Cookie("n", req.getParameter("a")));
        resp.addCookie(new Cookie(req.getParameter("a"), "v"));
        new Cookie("n", unknown);
        new Cookie("n", "v").setValue(req.getParameter("a"));
        new Cookie("n", "v").setPath(req.getParameter("a"));
        new HttpServletResponseWrapper().addHeader("X", req.getParameter("a"));
    }

    // The last position that is neither safe nor encoded decides.
    void positions(HttpServletRequest req, HttpServletResponse resp, String unknown) {
        resp.setHeader(req.getParameter("a"), unknown);
        resp.setHeader(unknown, req.getParameter("a"));
        resp.setHeader(req.getParameter("a"), "c");
        resp.setHeader(req.getParameter("a"), req.getParameter("b").replace("\n", ""));
        resp.setHeader(req.getParameter("a").replace("\n", ""), "c");
    }

    // Taking out a carriage return or a line feed: replace of exactly one of them, replaceAll of a pattern holding one.
    void breaks(HttpServletRequest req, HttpServletResponse resp, String target, boolean flag) {
        resp.setHeader("X", req.getParameter("a").replace("\r", "").replace("\n", ""));
        resp.setHeader("X", req.getParameter("a").replace("\r", ""));
        resp.setHeader("X", req.getParameter("a").replace('\n', ' '));
        resp.setHeader("X", req.getParameter("a").replace("\r\n", ""));
        resp.setHeader("X", req.getParameter("a").replace("a\r", ""));
        resp.setHeader("X", req.getParameter("a").replace("\r", "\n"));
        resp.setHeader("X", req.getParameter("a").replaceAll("[\r\n]", ""));
        resp.setHeader("X", req.getParameter("a").replaceAll("a\r", ""));
        resp.setHeader("X", req.getParameter("a").replaceAll("[\\r\\n]", ""));
        resp.setHeader("X", req.getParameter("a").replaceFirst("\r", ""));
        resp.setHeader("X", req.getParameter("a").replace(target, ""));
        String line = "\r";
        resp.setHeader("X", req.getParameter("a").replace(line, ""));
        String value = req.getParameter("a");
        if (flag) {
            value = value.replace("\r", "");
        }
        resp.setHeader("X", value);
        String kept = req.getParameter("a");
        kept.replace("\r", "");
        resp.setHeader("X", kept);
        resp.setHeader("X", req.getParameter("a").replace("\r", "").trim());
        resp.setHeader("X", req.getParameter("a").replace("\r", "").replace("x", req.getParameter("b")));
        resp.setHeader("X", req.getParameter("a").trim());
    }

    void encoders(HttpServletRequest req, HttpServletResponse resp) {
        resp.setHeader("X", Encode.forHtml(req.getParameter("a")));
        resp.setHeader("X", Encode.forUriComponent(req.getParameter("a")));
        resp.setHeader("X", Encode.forHtml(req.getParameter("a").replace("\r", "")));
        resp.setHeader("X", java.net.URLEncoder.encode(req.getParameter("a")));
    }
}

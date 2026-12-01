package p;

import java.io.IOException;
import java.net.URI;
import java.net.URL;
import java.net.URLConnection;
import java.net.Proxy;
import javax.servlet.http.HttpServletRequest;
import javax.servlet.http.HttpServletResponse;
import javax.servlet.http.HttpServletResponseWrapper;

public class W {
    private URL held;

    // sendRedirect: 1 for a tainted value, 2 for an unknown one, nothing for a constant.
    void redirects(HttpServletRequest req, HttpServletResponse resp, String unknown) throws IOException {
        resp.sendRedirect(req.getParameter("a"));
        resp.sendRedirect(unknown);
        resp.sendRedirect("/home");
        resp.sendRedirect("/a" + unknown);
        resp.sendRedirect("/a" + req.getParameter("a"));
        new HttpServletResponseWrapper().sendRedirect(unknown);
    }

    void jakarta(jakarta.servlet.http.HttpServletResponse resp, String unknown) throws IOException {
        resp.sendRedirect(unknown);
        resp.sendRedirect("/home");
        resp.setHeader("Location", unknown);
    }

    // Headers: only a Location header is a redirect. A tainted value passed directly reports nothing; one a caller hands to a parameter rises to 1.
    void headers(HttpServletRequest req, HttpServletResponse resp, String unknown, String name) {
        resp.setHeader("Location", unknown);
        resp.addHeader("location", unknown);
        resp.setHeader("Content-Type", unknown);
        resp.addHeader("X-Other", unknown);
        resp.setHeader("Location", "/home");
        resp.setHeader("Location", req.getParameter("a"));
        resp.setHeader(name, unknown);
        String local = "LOCATION";
        resp.addHeader(local, unknown);
        resp.setIntHeader("Location", 1);
    }

    void header(HttpServletResponse resp, String value) {
        resp.setHeader("Location", value);
    }

    void raised(HttpServletRequest req, HttpServletResponse resp) {
        header(resp, req.getParameter("a"));
    }

    // Outgoing requests: the receiver of openConnection, openStream and getContent is the sink.
    void opens(HttpServletRequest req, URL url, URI uri, Proxy proxy) throws IOException {
        url.openConnection();
        url.openConnection(proxy);
        url.openStream();
        url.getContent();
        url.getContent(new Class[0]);
        new URL(req.getParameter("u")).openStream();
        new URL("http", req.getParameter("u"), "/").openStream();
        new URL("http://example.com/" + req.getParameter("u")).openStream();
        new URL("http://example.com/").openStream();
        uri.toURL().openStream();
        held.openStream();
        URLConnection connection = url.openConnection();
        connection.getInputStream();
    }

    void caller(HttpServletRequest req) throws IOException {
        fetch(new URL(req.getParameter("u")));
    }

    void fetch(URL target) throws IOException {
        target.openStream();
    }

    // The wrapper and other implementations of the response are not sinks, only the interface is.
    void wrapped(HttpServletResponseWrapper wrapper, Mine mine, String unknown) throws IOException {
        wrapper.sendRedirect(unknown);
        wrapper.setHeader("Location", unknown);
        mine.sendRedirect(unknown);
        mine.setHeader("Location", unknown);
    }

    // The name decides a header: a constant other than Location is none, anything else is one.
    void names(HttpServletRequest req, HttpServletResponse resp, String unknown) {
        resp.setHeader(req.getParameter("n"), unknown);
        resp.setHeader(unknown, unknown);
        resp.setHeader(header, unknown);
        resp.setHeader("X-" + unknown, unknown);
        resp.setHeader("Location", unknown.trim());
        resp.setHeader(LOCATION, unknown);
    }

    private static final String LOCATION = "Location";

    private String header;

    // The Proxy argument of openConnection is a sink after the receiver; a constant receiver and the Class[] of getContent are none.
    void arguments(HttpServletRequest req, Proxy proxy, String unknown) throws IOException {
        new URL(req.getParameter("u")).openConnection(proxy);
        new URL("http://example.com/").openConnection(proxy);
        new URL("http://example.com/").getContent(new Class[] {Object.class});
    }

    // The URL constructors that carry a tainted argument into the receiver, measured one position at a time.
    void built(HttpServletRequest req) throws Exception {
        String t = req.getParameter("u");
        new URL(new URL(t), "x").openStream();
        new URL(new URL("http://example.com/"), t).openStream();
        new URL(t, "example.com", "/").openStream();
        new URL("http", t, "/").openStream();
        new URL("http", "example.com", t).openStream();
        new URL(t, "example.com", 80, "/").openStream();
        new URL("http", t, 80, "/").openStream();
        new URL("http", "example.com", 80, t).openStream();
        new URL(new URL("http://example.com/"), t, null).openStream();
        new URL(t, "example.com", 80, "/", null).openStream();
        new URL("http", "example.com", 80, t, null).openStream();
        URI.create(t).toURL().openStream();
        new URI(t).toURL().openStream();
    }
}

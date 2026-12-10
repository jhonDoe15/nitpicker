package p;

import java.io.IOException;
import java.io.PrintWriter;
import java.io.StringWriter;
import java.io.Writer;
import java.util.ArrayList;
import java.util.List;
import javax.servlet.ServletOutputStream;
import javax.servlet.http.HttpServletRequest;
import javax.servlet.http.HttpServletResponse;
import javax.servlet.http.HttpServletResponseWrapper;
import org.owasp.encoder.Encode;

public class Xss {
    private String field;

    // A writer of the response or any other PrintWriter: 1 for a tainted value, 2 for an unknown one.
    void writers(HttpServletRequest req, HttpServletResponse resp, String unknown) throws IOException {
        resp.getWriter().print(req.getParameter("a"));
        resp.getWriter().print(unknown);
        resp.getWriter().print("constant");
        PrintWriter out = resp.getWriter();
        out.println(req.getParameter("a"));
        out.write(req.getParameter("a"));
        out.append(req.getParameter("a"));
        out.format(req.getParameter("a"));
        out.printf("%s", req.getParameter("a"));
        out.write(req.getParameter("a").toCharArray());
        new PrintWriter(new StringWriter()).println(req.getParameter("a"));
        System.out.println(req.getParameter("a"));
    }

    // Numbers are no sink; a char taken from a tainted string is unknown.
    void kinds(HttpServletRequest req, PrintWriter out, int number, Object object, char letter, Writer writer) throws IOException {
        out.print(number);
        out.print(object);
        out.print(letter);
        out.print(req.getParameter("a").charAt(0));
        out.print(req.getParameterMap());
        out.print(this);
        writer.write(req.getParameter("a"));
    }

    void streams(HttpServletRequest req, HttpServletResponse resp, ServletOutputStream stream) throws IOException {
        ServletOutputStream out = resp.getOutputStream();
        out.print(req.getParameter("a"));
        out.println(req.getParameter("a"));
        out.write(req.getParameter("a").getBytes());
        stream.print(req.getParameter("a").charAt(0));
    }

    void statuses(HttpServletRequest req, HttpServletResponse resp, String unknown) throws IOException {
        resp.sendError(500, req.getParameter("a"));
        resp.sendError(500, unknown);
        resp.setStatus(500, unknown);
        new HttpServletResponseWrapper().sendError(500, unknown);
    }

    // Encoders: the result keeps the taint, but an XSS sink takes it as safe.
    void encoded(HttpServletRequest req, PrintWriter out, String unknown, boolean flag) {
        out.print(Encode.forHtml(req.getParameter("a")));
        out.print(Encode.forHtml(unknown));
        out.print(Encode.forUriComponent(req.getParameter("a")));
        out.print(Encode.forCDATA(req.getParameter("a")));
        out.print(Encode.forHtml(req.getParameter("a")) + "x");
        out.print(Encode.forHtml(req.getParameter("a")).trim());
        out.print(Encode.forHtml(req.getParameter("a")).replace("a", req.getParameter("b")));
        out.print(flag ? Encode.forHtml(req.getParameter("a")) : "c");
        out.print(flag ? Encode.forHtml(req.getParameter("a")) : unknown);
        out.print(String.format("%s", Encode.forHtml(req.getParameter("a"))));
        out.print(java.net.URLEncoder.encode(req.getParameter("a")));
        out.print(req.getParameter("a").replace("<", "&lt;"));
        out.print(req.getParameter("a").replace("\r", ""));
        out.printf(unknown, Encode.forHtml(req.getParameter("a")));
        out.printf(req.getParameter("a"), Encode.forHtml(unknown));
        out.printf(req.getParameter("a"), unknown);
        field = Encode.forHtml(req.getParameter("a"));
        out.print(field);
    }

    void escaped(HttpServletRequest req, PrintWriter out, com.google.common.escape.Escaper escaper) {
        out.print(escaper.escape(req.getParameter("a")));
    }

    void built(HttpServletRequest req, PrintWriter out) {
        StringBuilder mixed = new StringBuilder();
        mixed.append(Encode.forHtml(req.getParameter("a")));
        mixed.append(req.getParameter("c"));
        out.print(mixed.toString());
        StringBuilder clean = new StringBuilder("x");
        clean.append(Encode.forHtml(req.getParameter("a")));
        clean.append("lit");
        out.print(clean);
        List<String> list = new ArrayList<>();
        list.add(Encode.forHtml(req.getParameter("a")));
        out.print(list.get(0));
    }
}

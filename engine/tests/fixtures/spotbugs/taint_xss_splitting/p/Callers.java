package p;

import java.io.PrintWriter;
import javax.servlet.http.HttpServletRequest;
import javax.servlet.http.HttpServletResponse;
import org.owasp.encoder.Encode;

public class Callers {
    static String clean(String text) { return text.replace("\r", ""); }
    static String encode(String text) { return Encode.forHtml(text); }
    static String same(String text) { return text; }
    static String pick(String one, String other, boolean flag) { return flag ? one : other; }

    // Summaries of methods of the run keep the encodings.
    void summaries(HttpServletRequest req, PrintWriter out, HttpServletResponse resp, String unknown) {
        out.print(encode(req.getParameter("a")));
        out.print(encode(unknown));
        out.print(same(Encode.forHtml(req.getParameter("a"))));
        out.print(pick(Encode.forHtml(req.getParameter("a")), "c", true));
        out.print(pick(Encode.forHtml(req.getParameter("a")), req.getParameter("b"), true));
        resp.setHeader("X", clean(req.getParameter("a")));
        resp.setHeader("X", same(req.getParameter("a").replace("\r", "")));
        resp.setHeader("X", encode(req.getParameter("a")));
    }

    // A sink a parameter reaches waits for the calls of the run; an encoded value counts as safe there.
    void plain(PrintWriter out, String value) { out.print(value); }
    void callsPlain(HttpServletRequest req, PrintWriter out) { plain(out, req.getParameter("a")); }
    void constant(PrintWriter out, String value) { out.print(value); }
    void callsConstant(PrintWriter out) { constant(out, "c"); constant(out, Encode.forHtml("q")); }
    void encodedHere(PrintWriter out, String value) { out.print(value); }
    void callsEncodedHere(HttpServletRequest req, PrintWriter out, String unknown) {
        encodedHere(out, Encode.forHtml(req.getParameter("a")));
        encodedHere(out, unknown);
    }
    void encodedParameter(PrintWriter out, String value) { out.print(value); }
    void callsEncodedParameter(PrintWriter out, String unknown) { encodedParameter(out, Encode.forHtml(unknown)); }
    void trimmed(PrintWriter out, String value) { out.print(value); }
    void callsTrimmed(HttpServletRequest req, PrintWriter out) { trimmed(out, req.getParameter("a").trim()); }
    void lone(PrintWriter out, String value) { out.print(value); }
    void header(HttpServletResponse resp, String value) { resp.setHeader("X", value); }
    void callsHeader(HttpServletRequest req, HttpServletResponse resp) { header(resp, req.getParameter("a")); }
    void cleanHeader(HttpServletResponse resp, String value) { resp.setHeader("X", value); }
    void callsCleanHeader(HttpServletRequest req, HttpServletResponse resp) { cleanHeader(resp, req.getParameter("a").replace("\r", "")); }
    void loneHeader(HttpServletResponse resp, String value) { resp.setHeader("X", value); }
}

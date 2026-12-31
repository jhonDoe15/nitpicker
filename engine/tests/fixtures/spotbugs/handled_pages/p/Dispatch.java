package p;

import javax.servlet.RequestDispatcher;
import javax.servlet.ServletContext;
import javax.servlet.ServletRequest;
import javax.servlet.ServletResponse;
import javax.servlet.http.HttpServletRequest;
import javax.servlet.jsp.JspWriter;
import org.apache.jasper.runtime.JspRuntimeLibrary;

public class Dispatch {
    private RequestDispatcher field;
    private static final String PAGE = "/y";

    void set(RequestDispatcher next) {
        field = next;
    }

    void kept(HttpServletRequest request, ServletResponse response) {
        field.forward(request, response);
    }

    void constant(ServletContext context, HttpServletRequest request, ServletResponse response) {
        context.getRequestDispatcher(PAGE + "/x").include(request, response);
    }

    void named(ServletContext context, HttpServletRequest request, ServletResponse response) {
        context.getNamedDispatcher(request.getParameter("p")).forward(request, response);
    }

    void unused(HttpServletRequest request) {
        request.getRequestDispatcher(request.getParameter("p"));
    }

    void included(ServletRequest request, ServletResponse response, JspWriter out, String page) {
        JspRuntimeLibrary.include(request, response, "a.jsp", out, false);
        JspRuntimeLibrary.include(request, response, page, out, false);
    }

    void settled(ServletRequest request, ServletResponse response, JspWriter out, int number, boolean first) {
        JspRuntimeLibrary.include(request, response, "/a" + number, out, false);
        JspRuntimeLibrary.include(request, response, fixed(), out, false);
        String chosen = first ? "/a" : "/b";
        JspRuntimeLibrary.include(request, response, chosen, out, false);
        String padded = " /c ";
        JspRuntimeLibrary.include(request, response, padded.trim(), out, false);
    }

    static String fixed() {
        return "/g";
    }
}

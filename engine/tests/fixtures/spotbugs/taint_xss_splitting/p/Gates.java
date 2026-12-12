package p;

import java.io.PrintWriter;
import java.util.List;
import java.util.function.Consumer;
import javax.servlet.http.HttpServletRequest;
import javax.servlet.http.HttpServletResponse;
import javax.servlet.http.HttpServletResponseWrapper;

public class Gates {
    // Checked: the class declares a field, parameter or local variable of a servlet response type.
    static class Param {
        void plain(PrintWriter out, String value) { out.print(value); }
        void takes(HttpServletResponse response) { }
    }

    static class Field {
        HttpServletResponse response;
        void plain(PrintWriter out, String value) { out.print(value); }
    }

    static class Local {
        void plain(PrintWriter out, String value) { out.print(value); }
        void held(Object any) {
            HttpServletResponse response = (HttpServletResponse) any;
            System.out.println(response);
        }
    }

    static class Inferred {
        void plain(PrintWriter out, String value) { out.print(value); }
        void held(Object any) {
            var response = (HttpServletResponse) any;
            System.out.println(response);
        }
    }

    static class Loop {
        void plain(PrintWriter out, String value) { out.print(value); }
        void each(List<HttpServletResponse> all) {
            for (HttpServletResponse response : all) {
                System.out.println(response);
            }
        }
    }

    static class Lambda {
        void plain(PrintWriter out, String value) { out.print(value); }
        Consumer<HttpServletResponse> later() { return response -> { }; }
    }

    static class Pattern {
        void plain(PrintWriter out, String value) { out.print(value); }
        void test(Object any) {
            if (any instanceof HttpServletResponse response) {
                System.out.println(response);
            }
        }
    }

    static class Wrapper {
        void plain(PrintWriter out, String value) { out.print(value); }
        void takes(HttpServletResponseWrapper response) { }
    }

    // Not checked: casts, class literals, returned types, arrays, type arguments, requests, subclasses, abstract
    // methods and the variables of nested classes do not count.
    static class Cast {
        void plain(PrintWriter out, String value) { out.print(value); }
        Object cast(Object any) { return (HttpServletResponse) any; }
    }

    static class Literal {
        void plain(PrintWriter out, String value) { out.print(value); }
        Object kind() { return HttpServletResponse.class; }
    }

    static class Returned {
        void plain(PrintWriter out, String value) { out.print(value); }
        HttpServletResponse none() { return null; }
    }

    static class Arrays {
        void plain(PrintWriter out, String value) { out.print(value); }
        void takes(HttpServletResponse[] all) { }
    }

    static class Typed {
        void plain(PrintWriter out, String value) { out.print(value); }
        void takes(List<HttpServletResponse> all) { }
    }

    static class Request {
        void plain(PrintWriter out, String value) { out.print(value); }
        void takes(HttpServletRequest request) { }
    }

    static class Own extends HttpServletResponseWrapper {
    }

    static class Subclass {
        Own response;
        void plain(PrintWriter out, String value) { out.print(value); }
    }

    abstract static class Abstract {
        void plain(PrintWriter out, String value) { out.print(value); }
        abstract void takes(HttpServletResponse response);
    }

    static class Outer {
        void plain(PrintWriter out, String value) { out.print(value); }
        static class Inner {
            HttpServletResponse response;
        }
    }

    // Callers raise a finding to priority 1 only from classes that are checked themselves.
    static class Callers {
        void calls(HttpServletRequest request, PrintWriter out) {
            String value = request.getParameter("a");
            new Param().plain(out, value);
            new Cast().plain(out, value);
        }
    }

    static class Checked {
        HttpServletResponse response;
        void calls(HttpServletRequest request, PrintWriter out) {
            new Field().plain(out, request.getParameter("a"));
        }
    }
}

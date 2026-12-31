package p;
class Patterns { org.slf4j.Logger l;
void a(Object p) { if (p instanceof Long v) l.info("{}", v); }
void b(Object p) { if (p instanceof Long v) { l.info("{}", v); } }
void c(Object p) { if (!(p instanceof Long v)) return; l.info("{}", v); }
void d(Object p) { if (p instanceof final Long v) { l.info("{}", v); } }
void e(Object p) { switch (p) { case Long v -> l.info("{}", v); default -> { } } }
void f(Object p) { switch (p) { case String v -> l.info("{}", v); default -> { } } }
}
class Patterns2 { org.slf4j.Logger l;
void a(javax.servlet.http.HttpServletRequest q) { Object p = q.getParameter("a"); if (p instanceof String v) l.info("{}", v); }
void b(Object p) { Object q = "a"; if (q instanceof String v) l.info("{}", v); }
}

import java.util.*;
import javax.servlet.http.*;
public class Requests {
    String f;
    String a1(HttpServletRequest r) { StringBuilder b = new StringBuilder(); b.append("<a>"); b.append(r.getParameter("x")); b.append("</a>"); return b.toString(); }
    String a2(String x) { StringBuilder b = new StringBuilder(); b.append("<a>"); b.append(x); b.append("</a>"); return b.toString(); }
    String a3(HttpServletRequest r) { return "<a>" + r.getParameter("x") + "</a>"; }
    String a4(HttpServletRequest r) { return new StringBuilder().append("<a>").append(r.getParameter("x")).append("</a>").toString(); }
    String a5(HttpServletRequest r) { return new StringBuilder("<a>").append(r.getParameter("x")).toString(); }
    String a6(HttpServletRequest r) { return new StringBuilder("a").append(r.getParameter("x")).append("<b>").toString(); }
    String a7(HttpServletRequest r) { return new StringBuilder("<").append(r.getParameter("x")).append(">").toString(); }
    String a8(HttpServletRequest r) { return new StringBuilder("a<b").append(r.getParameter("x")).toString(); }
    String a9(HttpServletRequest r) { return new StringBuilder("a>b").append(r.getParameter("x")).toString(); }
    String b1(HttpServletRequest r) { return new StringBuilder("<!-- ").append(r.getParameter("x")).toString(); }
    String b2(HttpServletRequest r) { return new StringBuilder("</a>").append(r.getParameter("x")).toString(); }
    String b3(HttpServletRequest r) { return new StringBuilder("<a href='").append(r.getParameter("x")).toString(); }
    String b4(HttpServletRequest r) { return new StringBuilder("text <a>").append(r.getParameter("x")).toString(); }
    String b5(HttpServletRequest r) { return new StringBuilder("< a").append(r.getParameter("x")).toString(); }
    String b6(HttpServletRequest r) { return new StringBuilder("<?xml version='1'?>").append(r.getParameter("x")).toString(); }
    String b7(HttpServletRequest r) { return new StringBuilder("<a/>").append(r.getParameter("x")).toString(); }
    String b8(HttpServletRequest r) { return new StringBuilder(" <a>").append(r.getParameter("x")).toString(); }
    String b9(HttpServletRequest r) { return new StringBuilder("<9>").append(r.getParameter("x")).toString(); }
    String c1(HttpServletRequest r) { return new StringBuilder("<A>").append(r.getParameter("x")).toString(); }
    String c2(HttpServletRequest r) { return new StringBuffer("<a>").append(r.getParameter("x")).toString(); }
    String c3(HttpServletRequest r) { return "<a>".concat(r.getParameter("x")); }
    String c4(HttpServletRequest r) { return String.format("<a>%s</a>", r.getParameter("x")); }
    String c5(HttpServletRequest r) { StringBuilder b = new StringBuilder(); b.append("<a>").append(1).append(r.getParameter("x")); return b.toString(); }
    String c6(HttpServletRequest r) { StringBuilder b = new StringBuilder(); b.append("<a>"); b.append("t"); b.append(r.getParameter("x")); return b.toString(); }
    String c7(HttpServletRequest r) { StringBuilder b = new StringBuilder(); b.append(r.getParameter("x")); b.append("<a>"); return b.toString(); }
    String c8(HttpServletRequest r) { StringBuilder b = new StringBuilder(); b.append("<a>"); b.append(r.getParameter("x")).append(r.getParameter("y")); return b.toString(); }
    String c9(HttpServletRequest r) { StringBuilder b = new StringBuilder(); b.append("<a>"); b.append(r.getParameter("x")); b.append("<b>"); b.append(r.getParameter("y")); return b.toString(); }
    String d1(HttpServletRequest r) { StringBuilder b = new StringBuilder(); if (f != null) { b.append("<a>"); } b.append(r.getParameter("x")); return b.toString(); }
    String d2(String x) { StringBuilder b = new StringBuilder("<a>"); b.append(f); return b.toString(); }
    String d3(String x) { StringBuilder b = new StringBuilder("<a>"); b.append("safe"); return b.toString(); }
    String d4(int x) { StringBuilder b = new StringBuilder("<a>"); b.append(x); return b.toString(); }
    String d5(Object x) { StringBuilder b = new StringBuilder("<a>"); b.append(x); return b.toString(); }
    void d6(HttpServletRequest r, StringBuilder b) { b.append("<a>").append(r.getParameter("x")); }
    void d7(HttpServletRequest r, StringBuilder b) { b.append(r.getParameter("x")); }
    void d8(HttpServletRequest r, StringBuilder b) { d7(r, b.append("<a>")); }
    String d9(HttpServletRequest r) { String s = "<a>"; s += r.getParameter("x"); return s; }
    String e1(HttpServletRequest r) { String t = r.getParameter("x"); String s = "<a>"; s = s + t; s = s + "</a>"; return s; }
    String e2(HttpServletRequest r) { return "<" + r.getParameter("x") + ">" + r.getParameter("y") + "</a>"; }
    String e3(HttpServletRequest r) { return r.getParameter("x") + "<br>"; }
    String e4(HttpServletRequest r) { StringBuilder b = new StringBuilder("<a>"); b.append(r.getParameter("x").replace("<", "&lt;")); return b.toString(); }
    String e5(HttpServletRequest r) { StringBuilder b = new StringBuilder("<a>"); b.append(Integer.parseInt(r.getParameter("x"))); return b.toString(); }
    String e6(HttpServletRequest r) { StringBuilder b = new StringBuilder("<a>"); b.insert(0, r.getParameter("x")); return b.toString(); }
    String e7(HttpServletRequest r) { StringBuilder b = new StringBuilder("<a>"); b.append(r.getParameter("x"), 0, 1); return b.toString(); }
    String e8(HttpServletRequest r) { StringBuilder b = new StringBuilder(); b.append('<').append("a").append('>').append(r.getParameter("x")); return b.toString(); }
    String e9() { StringBuilder b = new StringBuilder("<a>"); b.append(System.getProperty("x")); return b.toString(); }
    String f1() { StringBuilder b = new StringBuilder("<a>"); b.append(new Date().toString()); return b.toString(); }
    String f2(Map<String, String> m) { StringBuilder b = new StringBuilder("<a>"); b.append(m.get("x")); return b.toString(); }
    String f3(HttpServletRequest r) { StringBuilder b = new StringBuilder("<a>"); for (String s : r.getParameterValues("x")) { b.append("<i>").append(s).append("</i>"); } return b.toString(); }
    String f4(HttpServletRequest r) { StringBuilder b = new StringBuilder("List<String>"); b.append(r.getParameter("x")); return b.toString(); }
    String f5(HttpServletRequest r) { StringBuilder b = new StringBuilder("a -> <b "); b.append(r.getParameter("x")); return b.toString(); }
    String f6(HttpServletRequest r) { StringBuilder b = new StringBuilder("<a"); b.append(r.getParameter("x")); return b.toString(); }
    String f7(HttpServletRequest r) { StringBuilder b = new StringBuilder("a></b"); b.append(r.getParameter("x")); return b.toString(); }
    String f8(HttpServletRequest r) { StringBuilder b = new StringBuilder("<init>"); b.append(r.getParameter("x")); return b.toString(); }
    String f9(HttpServletRequest r) { StringBuilder b = new StringBuilder("<html:a>"); b.append(r.getParameter("x")); return b.toString(); }
    String g1(HttpServletRequest r) { StringBuilder b = new StringBuilder("<a-b_c.d>"); b.append(r.getParameter("x")); return b.toString(); }
    String g2(HttpServletRequest r) { StringBuilder b = new StringBuilder("<a>\n"); b.append(r.getParameter("x")); return b.toString(); }
    String g3(HttpServletRequest r) { StringBuilder b = new StringBuilder("x\n<a>"); b.append(r.getParameter("x")); return b.toString(); }
    String g4(HttpServletRequest r) { StringBuilder b = new StringBuilder("<>"); b.append(r.getParameter("x")); return b.toString(); }
    String g5(HttpServletRequest r) { StringBuilder b = new StringBuilder("x <= y"); b.append(r.getParameter("x")); return b.toString(); }
    String g6(HttpServletRequest r) { StringBuilder b = new StringBuilder("<a>").append("text"); b.append(r.getParameter("x")); return b.toString(); }
    static final String TAG = "<a>";
    String g7(HttpServletRequest r) { StringBuilder b = new StringBuilder(TAG); b.append(r.getParameter("x")); return b.toString(); }
    static String tag = "<a>";
    String g8(HttpServletRequest r) { StringBuilder b = new StringBuilder(tag); b.append(r.getParameter("x")); return b.toString(); }
    String esc(String x) { return x.replace("<", "&lt;").replace(">", "&gt;").replace("&", "&amp;"); }
    String g9(HttpServletRequest r) { StringBuilder b = new StringBuilder("<a>"); b.append(esc(r.getParameter("x"))); return b.toString(); }
    void h1(HttpServletRequest r, java.io.Writer w) throws Exception { w.write("<a>"); w.write(r.getParameter("x")); }
}

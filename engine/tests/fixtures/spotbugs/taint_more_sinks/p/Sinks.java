package p;

import java.net.URLEncoder;
import java.sql.Connection;
import java.util.Map;
import javax.el.ExpressionFactory;
import javax.mail.internet.MimeMessage;
import javax.script.ScriptEngine;
import javax.servlet.http.HttpServletRequest;
import javax.xml.xpath.XPath;
import org.apache.commons.httpclient.methods.GetMethod;
import org.apache.http.client.methods.HttpGet;
import org.apache.struts.action.ActionForward;
import org.apache.xpath.XPathAPI;
import org.springframework.beans.BeanUtils;
import org.springframework.expression.ExpressionParser;
import org.springframework.web.servlet.ModelAndView;

public class Sinks {
    private XPath xpath;
    private ExpressionParser parser;
    private ExpressionFactory factory;
    private ScriptEngine engine;
    private Connection connection;
    private MimeMessage message;
    private String field;

    void xpath(HttpServletRequest request, String text) throws Exception {
        xpath.compile(request.getParameter("a"));
        xpath.compile(text);
        xpath.compile(field);
        xpath.compile("constant");
        xpath.compile("a" + text);
        xpath.compile(URLEncoder.encode(text, "UTF-8"));
    }

    void xpathCalled(HttpServletRequest request, String handed) throws Exception {
        xpath.compile(handed);
    }

    void api(HttpServletRequest request, String text) throws Exception {
        XPathAPI.selectNodeList(null, request.getParameter("a"));
        XPathAPI.selectNodeList(null, text);
        XPathAPI.selectNodeList(null, field);
        XPathAPI.selectNodeList(null, "constant");
        XPathAPI.selectNodeList(null, "a" + text);
        XPathAPI.selectNodeList(null, URLEncoder.encode(text, "UTF-8"));
    }

    void apiCalled(HttpServletRequest request, String handed) throws Exception {
        XPathAPI.selectNodeList(null, handed);
    }

    void spel(HttpServletRequest request, String text) throws Exception {
        parser.parseExpression(request.getParameter("a"));
        parser.parseExpression(text);
        parser.parseExpression(field);
        parser.parseExpression("constant");
        parser.parseExpression("a" + text);
        parser.parseExpression(URLEncoder.encode(text, "UTF-8"));
    }

    void spelCalled(HttpServletRequest request, String handed) throws Exception {
        parser.parseExpression(handed);
    }

    void el(HttpServletRequest request, String text) throws Exception {
        factory.createValueExpression(null, request.getParameter("a"), Object.class);
        factory.createValueExpression(null, text, Object.class);
        factory.createValueExpression(null, field, Object.class);
        factory.createValueExpression(null, "constant", Object.class);
        factory.createValueExpression(null, "a" + text, Object.class);
        factory.createValueExpression(null, URLEncoder.encode(text, "UTF-8"), Object.class);
    }

    void elCalled(HttpServletRequest request, String handed) throws Exception {
        factory.createValueExpression(null, handed, Object.class);
    }

    void script(HttpServletRequest request, String text) throws Exception {
        engine.eval(request.getParameter("a"));
        engine.eval(text);
        engine.eval(field);
        engine.eval("constant");
        engine.eval("a" + text);
        engine.eval(URLEncoder.encode(text, "UTF-8"));
    }

    void scriptCalled(HttpServletRequest request, String handed) throws Exception {
        engine.eval(handed);
    }

    void catalog(HttpServletRequest request, String text) throws Exception {
        connection.setCatalog(request.getParameter("a"));
        connection.setCatalog(text);
        connection.setCatalog(field);
        connection.setCatalog("constant");
        connection.setCatalog("a" + text);
        connection.setCatalog(URLEncoder.encode(text, "UTF-8"));
    }

    void catalogCalled(HttpServletRequest request, String handed) throws Exception {
        connection.setCatalog(handed);
    }

    void subject(HttpServletRequest request, String text) throws Exception {
        message.setSubject(request.getParameter("a"));
        message.setSubject(text);
        message.setSubject(field);
        message.setSubject("constant");
        message.setSubject("a" + text);
        message.setSubject(URLEncoder.encode(text, "UTF-8"));
    }

    void subjectCalled(HttpServletRequest request, String handed) throws Exception {
        message.setSubject(handed);
    }

    void header(HttpServletRequest request, String text) throws Exception {
        message.addHeader("a", request.getParameter("a"));
        message.addHeader("a", text);
        message.addHeader("a", field);
        message.addHeader("a", "constant");
        message.addHeader("a", "a" + text);
        message.addHeader("a", URLEncoder.encode(text, "UTF-8"));
    }

    void headerCalled(HttpServletRequest request, String handed) throws Exception {
        message.addHeader("a", handed);
    }

    void headerName(HttpServletRequest request, String text) throws Exception {
        message.addHeader(request.getParameter("a"), "a");
        message.addHeader(text, "a");
        message.addHeader(field, "a");
        message.addHeader("constant", "a");
        message.addHeader("a" + text, "a");
        message.addHeader(URLEncoder.encode(text, "UTF-8"), "a");
    }

    void headerNameCalled(HttpServletRequest request, String handed) throws Exception {
        message.addHeader(handed, "a");
    }

    void pollution(HttpServletRequest request, String text) throws Exception {
        new GetMethod(request.getParameter("a"));
        new GetMethod(text);
        new GetMethod(field);
        new GetMethod("constant");
        new GetMethod("a" + text);
        new GetMethod(URLEncoder.encode(text, "UTF-8"));
    }

    void pollutionCalled(HttpServletRequest request, String handed) throws Exception {
        new GetMethod(handed);
    }

    void get(HttpServletRequest request, String text) throws Exception {
        new HttpGet(request.getParameter("a"));
        new HttpGet(text);
        new HttpGet(field);
        new HttpGet("constant");
        new HttpGet("a" + text);
        new HttpGet(URLEncoder.encode(text, "UTF-8"));
    }

    void getCalled(HttpServletRequest request, String handed) throws Exception {
        new HttpGet(handed);
    }

    void copy(HttpServletRequest request, String text) throws Exception {
        BeanUtils.copyProperties(request.getParameter("a"), new Object());
        BeanUtils.copyProperties(text, new Object());
        BeanUtils.copyProperties(field, new Object());
        BeanUtils.copyProperties("constant", new Object());
        BeanUtils.copyProperties("a" + text, new Object());
        BeanUtils.copyProperties(URLEncoder.encode(text, "UTF-8"), new Object());
    }

    void copyCalled(HttpServletRequest request, String handed) throws Exception {
        BeanUtils.copyProperties(handed, new Object());
    }

    void view(HttpServletRequest request, String text) throws Exception {
        new ModelAndView(request.getParameter("a"));
        new ModelAndView(text);
        new ModelAndView(field);
        new ModelAndView("constant");
        new ModelAndView("a" + text);
        new ModelAndView(URLEncoder.encode(text, "UTF-8"));
    }

    void viewCalled(HttpServletRequest request, String handed) throws Exception {
        new ModelAndView(handed);
    }

    void viewName(HttpServletRequest request, String text) throws Exception {
        new ModelAndView().setViewName(request.getParameter("a"));
        new ModelAndView().setViewName(text);
        new ModelAndView().setViewName(field);
        new ModelAndView().setViewName("constant");
        new ModelAndView().setViewName("a" + text);
        new ModelAndView().setViewName(URLEncoder.encode(text, "UTF-8"));
    }

    void viewNameCalled(HttpServletRequest request, String handed) throws Exception {
        new ModelAndView().setViewName(handed);
    }

    void forward(HttpServletRequest request, String text) throws Exception {
        new ActionForward(request.getParameter("a"));
        new ActionForward(text);
        new ActionForward(field);
        new ActionForward("constant");
        new ActionForward("a" + text);
        new ActionForward(URLEncoder.encode(text, "UTF-8"));
    }

    void forwardCalled(HttpServletRequest request, String handed) throws Exception {
        new ActionForward(handed);
    }

    void format(HttpServletRequest request, String text) throws Exception {
        String.format(request.getParameter("a"), 1);
        String.format(text, 1);
        String.format(field, 1);
        String.format("constant", 1);
        String.format("a" + text, 1);
        String.format(URLEncoder.encode(text, "UTF-8"), 1);
    }

    void formatCalled(HttpServletRequest request, String handed) throws Exception {
        String.format(handed, 1);
    }

    void print(HttpServletRequest request, String text) throws Exception {
        System.out.printf(request.getParameter("a"), 1);
        System.out.printf(text, 1);
        System.out.printf(field, 1);
        System.out.printf("constant", 1);
        System.out.printf("a" + text, 1);
        System.out.printf(URLEncoder.encode(text, "UTF-8"), 1);
    }

    void printCalled(HttpServletRequest request, String handed) throws Exception {
        System.out.printf(handed, 1);
    }

    void attribute(HttpServletRequest request, String text) throws Exception {
        request.getSession().setAttribute(request.getParameter("a"), "a");
        request.getSession().setAttribute(text, "a");
        request.getSession().setAttribute(field, "a");
        request.getSession().setAttribute("constant", "a");
        request.getSession().setAttribute("a" + text, "a");
        request.getSession().setAttribute(URLEncoder.encode(text, "UTF-8"), "a");
    }

    void attributeCalled(HttpServletRequest request, String handed) throws Exception {
        request.getSession().setAttribute(handed, "a");
    }

    void attributeValue(HttpServletRequest request, String text) throws Exception {
        request.getSession().setAttribute("a", request.getParameter("a"));
        request.getSession().setAttribute("a", text);
        request.getSession().setAttribute("a", field);
        request.getSession().setAttribute("a", "constant");
        request.getSession().setAttribute("a", "a" + text);
        request.getSession().setAttribute("a", URLEncoder.encode(text, "UTF-8"));
    }

    void attributeValueCalled(HttpServletRequest request, String handed) throws Exception {
        request.getSession().setAttribute("a", handed);
    }

    void calls(HttpServletRequest request) throws Exception {
        xpathCalled(request, request.getParameter("a"));
        apiCalled(request, request.getParameter("a"));
        spelCalled(request, request.getParameter("a"));
        elCalled(request, request.getParameter("a"));
        scriptCalled(request, request.getParameter("a"));
        catalogCalled(request, request.getParameter("a"));
        subjectCalled(request, request.getParameter("a"));
        headerCalled(request, request.getParameter("a"));
        headerNameCalled(request, request.getParameter("a"));
        pollutionCalled(request, request.getParameter("a"));
        getCalled(request, request.getParameter("a"));
        copyCalled(request, request.getParameter("a"));
        viewCalled(request, request.getParameter("a"));
        viewNameCalled(request, request.getParameter("a"));
        forwardCalled(request, request.getParameter("a"));
        formatCalled(request, request.getParameter("a"));
        printCalled(request, request.getParameter("a"));
        attributeCalled(request, request.getParameter("a"));
        attributeValueCalled(request, request.getParameter("a"));
    }

    void populate(HttpServletRequest request, Map<String, Object> values, Object bean) throws Exception {
        org.apache.commons.beanutils.BeanUtils.populate(bean, values);
        org.apache.commons.beanutils.BeanUtils.populate(bean, request.getParameterMap());
        BeanUtils.copyProperties(bean, values);
    }
}

package p;

import javax.servlet.http.HttpServletRequest;
import org.hibernate.Session;
import org.hibernate.impl.SessionImpl;

public class H3 {
    Object session(Session session, HttpServletRequest request, String query) {
        session.createQuery(request.getParameter("q"));
        session.createSQLQuery(query);
        session.createSQLQuery("select 1");
        return session.getNamedQuery(request.getParameter("q"));
    }

    Object classic(org.hibernate.classic.Session session, SessionImpl impl, HttpServletRequest request) {
        session.createSQLQuery(request.getParameter("q"));
        return impl.createQuery(request.getParameter("q"));
    }
}

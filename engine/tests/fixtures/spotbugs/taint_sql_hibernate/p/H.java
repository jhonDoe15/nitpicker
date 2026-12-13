package p;

import javax.persistence.EntityManager;
import javax.servlet.http.HttpServletRequest;
import org.apache.openjpa.persistence.OpenJPAEntityManager;
import org.hibernate.Session;
import org.hibernate.criterion.Expression;
import org.hibernate.criterion.Restrictions;
import org.hibernate.type.Type;

public class H {
    Object session(Session session, HttpServletRequest request, String query) {
        session.createQuery(request.getParameter("q"));
        session.createQuery(query);
        session.createQuery("from User");
        session.createSQLQuery(request.getParameter("q"));
        session.createNativeQuery(request.getParameter("q"));
        return session.createQuery(request.getParameter("q"), String.class);
    }

    Object manager(EntityManager manager, HttpServletRequest request) {
        manager.createNativeQuery(request.getParameter("q"));
        return manager.createQuery(request.getParameter("q"), String.class);
    }

    Object openJpa(OpenJPAEntityManager manager, HttpServletRequest request) {
        manager.createQuery(request.getParameter("q"));
        manager.createNativeQuery(request.getParameter("q"));
        return manager.createQuery(request.getParameter("q"), String.class);
    }

    Object criteria(HttpServletRequest request, String sql, Object[] values, Type[] types, Type type) {
        Restrictions.sqlRestriction(request.getParameter("w"));
        Restrictions.sqlRestriction(sql, values, types);
        Restrictions.sqlRestriction("1 = 1", request.getParameter("v"), type);
        Expression.sqlRestriction(sql, request.getParameter("v"), type);
        Expression.sqlRestriction(request.getParameter("w"));
        return Restrictions.like(request.getParameter("w"), sql);
    }
}

package p;

import jakarta.persistence.EntityManager;
import java.util.List;

class Pages {
    private EntityManager em;

    Object byId(long id) {
        return em.createQuery("from Row r where r.id = :id").setMaxResults(1).getResultList();
    }

    Object byIdSelected(long id) {
        return em.createQuery("select r from Row r where r.id = ?1").setMaxResults(1).getResultList();
    }

    Object itemsOfOne(long id) {
        return em.createQuery("select r.items from Row r where r.id = :id").setMaxResults(1).getResultList(); // reported
    }

    Object nativeColumns(long id) {
        return em.createNativeQuery("select o.name from order_items o where o.id = ?").setMaxResults(1).getResultList();
    }

    Object byIdAndState(long id) {
        return em.createQuery("from Row r where r.id = :id and r.state = :s").setMaxResults(1).getResultList(); // reported
    }

    Object byAccount(long account) {
        return em.createQuery("from Row r where r.account.id = :a").setMaxResults(1).getResultList(); // reported
    }

    Object either(long id) {
        return em.createQuery("from Row r where r.id = :id or r.open = true").setMaxResults(1).getResultList(); // reported
    }

    Object joined(long id) {
        return em.createQuery("from Row r join r.items i where r.id = :id").setMaxResults(1).getResultList(); // reported
    }

    Object ambiguous(String code) {
        List<Object> two = em.createQuery("from Row r where r.code = :c").setMaxResults(2).getResultList();
        if (two.size() > 1) {
            throw new IllegalStateException("ambiguous");
        }
        return two.get(0);
    }

    Object readFirst(String code) {
        List<Object> two = em.createQuery("from Row r where r.code = :c").setMaxResults(2).getResultList(); // reported
        Object first = two.get(0);
        if (two.size() > 1) {
            throw new IllegalStateException("ambiguous");
        }
        return first;
    }

    Object onlyLogged(String code) {
        List<Object> two = em.createQuery("from Row r where r.code = :c").setMaxResults(2).getResultList(); // reported
        if (two.size() > 1) {
            System.out.println("ambiguous");
        }
        return two.get(0);
    }
}

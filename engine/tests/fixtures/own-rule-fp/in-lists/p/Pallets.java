package p;

import jakarta.persistence.EntityManager;
import java.util.ArrayList;
import java.util.Collections;
import java.util.List;
import java.util.Set;
import java.util.stream.Collectors;

// Lists taken from a page of rows stay reported: proving them bounded needs data flow the rule does not have.
public class Pallets {
    enum Grain {
        OAK, ASH
    }

    private final int slab = 100;

    private final EntityManager em;

    Pallets(EntityManager em) {
        this.em = em;
    }

    List<Long> fannedOut() {
        List<Pallet> rows = em.createQuery("select p from Pallet p order by p.id", Pallet.class).setMaxResults(300).getResultList();
        List<Long> ids = rows.stream().collect(Collectors.flatMapping(p -> p.slats().stream(), Collectors.toList()));
        return em.createQuery("select s.id from Slat s where s.pallet.id in :ids", Long.class).setParameter("ids", ids).getResultList();
    }

    List<Long> folded() {
        List<Pallet> rows = em.createQuery("select p from Pallet p order by p.id", Pallet.class).setMaxResults(300).getResultList();
        List<Long> ids = rows.stream().map(Pallet::slats).collect(ArrayList::new, List::addAll, List::addAll);
        return em.createQuery("select s.id from Slat s where s.pallet.id in :ids", Long.class).setParameter("ids", ids).getResultList();
    }

    List<Long> slabbed(int slab) {
        List<Pallet> rows = em.createQuery("select p from Pallet p order by p.id", Pallet.class).setMaxResults(slab).getResultList();
        List<Long> ids = rows.stream().map(Pallet::id).toList();
        return em.createQuery("select s.id from Slat s where s.pallet.id in :ids", Long.class).setParameter("ids", ids).getResultList();
    }

    List<Long> innerLimit(List<Grain> grains) {
        List<Pallet> rows = em.createQuery("select p from Pallet p where p.yard in :yards order by p.id", Pallet.class)
                .setParameter("yards", em.createQuery("select y from Yard y order by y.id", Yard.class).setMaxResults(10).getResultList())
                .getResultList();
        List<Long> ids = rows.stream().map(Pallet::id).toList();
        return em.createQuery("select s.id from Slat s where s.pallet.id in :ids", Long.class).setParameter("ids", ids).getResultList();
    }

    List<Long> topped(List<Long> extra) {
        List<Pallet> rows = em.createQuery("select p from Pallet p order by p.id", Pallet.class).setMaxResults(300).getResultList();
        List<Long> ids = rows.stream().map(Pallet::id).collect(Collectors.toList());
        Collections.addAll(ids, extra.toArray(new Long[0]));
        return em.createQuery("select s.id from Slat s where s.pallet.id in :ids", Long.class).setParameter("ids", ids).getResultList();
    }

    List<Long> doubledUp() {
        List<Pallet> rows = em.createQuery("select p from Pallet p order by p.id", Pallet.class).setMaxResults(50_000).getResultList();
        List<Long> ids = rows.stream().map(Pallet::id).toList();
        return em.createQuery("select s.id from Slat s where s.pallet.id in :ids or s.reserveSlat.id in :ids", Long.class)
                .setParameter("ids", ids).getResultList();
    }

    List<Long> forked(Set<Grain> grains, boolean invert) {
        if (!invert) {
            String jpql = "select p.id from Pallet p where p.grain in :grains";
            return em.createQuery(jpql, Long.class).setParameter("grains", grains).getResultList();
        }
        String jpql = "select p.id from Pallet p where p.grain not in :grains";
        return em.createQuery(jpql, Long.class).setParameter("grains", grains).getResultList();
    }

    List<Long> twoNames(boolean wide) {
        if (wide) {
            Set<Grain> plucked = Set.copyOf(List.of(Grain.OAK));
            return em.createQuery("select p.id from Pallet p where p.grain in :plucked", Long.class).setParameter("plucked", plucked).getResultList();
        }
        List<Long> plucked = em.createQuery("select p.id from Pallet p", Long.class).getResultList();
        return em.createQuery("select s.id from Slat s where s.pallet.id in :plucked", Long.class).setParameter("plucked", plucked).getResultList();
    }

    List<Long> grainsOf(Set<Grain> grains) {
        return em.createQuery("select p.id from Pallet p where p.grain in :grains", Long.class).setParameter("grains", grains).getResultList();
    }

    record Pallet(Long id, List<Long> slats) {
    }

    record Yard(Long id) {
    }
}

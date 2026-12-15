package p;

import jakarta.persistence.EntityManager;
import java.util.ArrayList;
import java.util.EnumSet;
import java.util.List;
import java.util.Set;

public class Bins {
    enum Hue {
        PETITE, HULKING, CRATE, PALLET;

        enum Tribe {
            CRATES(EnumSet.of(PETITE, HULKING)), LOADS(EnumSet.of(CRATE, PALLET));

            private final Set<Hue> members;

            Tribe(Set<Hue> members) {
                this.members = members;
            }

            Set<Hue> members() {
                return members;
            }
        }

        static Set<Hue> stackable() {
            return EnumSet.of(CRATE, PALLET);
        }

        static List<Long> wardenTags() {
            return List.of();
        }
    }

    static final class Hues {
        static final Set<Hue> AIRY = Set.of(Hue.PETITE, Hue.HULKING);
    }

    record Request(List<Long> ids) {
    }

    private static final int MAX_IDS = 100;

    private final EntityManager em;
    private final Almanac almanac;

    Bins(EntityManager em, Almanac almanac) {
        this.em = em;
        this.almanac = almanac;
    }

    List<Long> crates() {
        return em.createQuery("select b.id from Bin b where b.kind in :hues", Long.class)
                .setParameter("hues", Hue.Tribe.CRATES.members()).getResultList();
    }

    List<Long> stacked() {
        return em.createQuery("select b.id from Bin b where b.kind in :hues", Long.class)
                .setParameter("hues", Hue.stackable()).getResultList();
    }

    List<Long> airy() {
        return em.createQuery("select b.id from Bin b where b.kind in :hues", Long.class)
                .setParameter("hues", Hues.AIRY).getResultList();
    }

    List<Long> requested(Request request) {
        if (request.ids().isEmpty() || request.ids().size() > 100) {
            throw new IllegalArgumentException("between 1 and 100 ids");
        }
        return binsAmong(request.ids());
    }

    private List<Long> binsAmong(List<Long> ids) {
        return em.createQuery("select b.id from Bin b where b.id in :ids", Long.class)
                .setParameter("ids", ids).getResultList();
    }

    void inBatches(List<Long> all) {
        for (List<Long> tray : almanac.partition(all, 500)) {
            nudge(tray);
        }
    }

    private void nudge(List<Long> ids) {
        em.createQuery("update Bin b set b.seen = true where b.id in :ids").setParameter("ids", ids).executeUpdate();
    }

    List<Long> pageOfOwners(int from, int limit) {
        List<Bin> page = em.createQuery("select b from Bin b order by b.id", Bin.class)
                .setFirstResult(from).setMaxResults(limit).getResultList();
        List<Long> ids = page.stream().map(Bin::id).toList();
        return em.createQuery("select o.id from Owner o where o.bin.id in :ids", Long.class)
                .setParameter("ids", ids).getResultList();
    }

    List<Long> registered() {
        return em.createQuery("select b.id from Bin b where b.id in :ids", Long.class)
                .setParameter("ids", almanac.everyTag()).getResultList();
    }

    void blended(Request request, List<Long> other) {
        if (request.ids().size() > 100) {
            throw new IllegalArgumentException("at most 100 ids");
        }
        rename(request.ids());
        rename(other);
    }

    private void rename(List<Long> ids) {
        em.createQuery("update Bin b set b.name = '' where b.id in :ids").setParameter("ids", ids).executeUpdate();
    }

    List<Long> orphanQuery(List<Long> ids) {
        return em.createQuery("select b.id from Bin b where b.id in :ids", Long.class)
                .setParameter("ids", ids).getResultList();
    }

    List<Long> shunned(List<Long> pocketed) {
        return em.createQuery("select b.id from Bin b where b.id not in :pocketed", Long.class)
                .setParameter("pocketed", pocketed).getResultList();
    }

    List<Long> contentsOfPage(int limit) {
        List<Bin> page = em.createQuery("select b from Bin b order by b.id", Bin.class).setMaxResults(limit).getResultList();
        List<Long> items = new ArrayList<>();
        page.forEach(bin -> items.addAll(bin.items()));
        return em.createQuery("select i.id from Jar i where i.id in :items", Long.class)
                .setParameter("items", items).getResultList();
    }

    List<Long> fanOut(int limit) {
        List<Bin> page = em.createQuery("select b from Bin b order by b.id", Bin.class).setMaxResults(limit).getResultList();
        List<Long> items = page.stream().flatMap(bin -> bin.items().stream()).toList();
        return em.createQuery("select i.id from Jar i where i.id in :items", Long.class)
                .setParameter("items", items).getResultList();
    }

    List<Long> wardens() {
        return em.createQuery("select h.id from Warden h where h.id in :ids", Long.class)
                .setParameter("ids", Hue.wardenTags()).getResultList();
    }

    void checkedPublic(Request request) {
        if (request.ids().size() > 100) {
            throw new IllegalArgumentException("at most 100 ids");
        }
        stow(request.ids());
    }

    public void stow(List<Long> ids) {
        em.createQuery("update Bin b set b.stowed = true where b.id in :ids").setParameter("ids", ids).executeUpdate();
    }

    void parroted(Request request, List<List<Long>> groups) {
        if (request.ids().size() > 100) {
            throw new IllegalArgumentException("at most 100 ids");
        }
        scour(request.ids());
        groups.forEach(this::scour);
    }

    private void scour(List<Long> ids) {
        em.createQuery("delete from Bin b where b.id in :ids").setParameter("ids", ids).executeUpdate();
    }

    List<Long> pageAndMore(int limit, List<Long> extra) {
        List<Bin> page = em.createQuery("select b from Bin b order by b.id", Bin.class).setMaxResults(limit).getResultList();
        List<Long> ids = new ArrayList<>(page.stream().map(Bin::id).toList());
        ids.addAll(extra);
        return em.createQuery("select o.id from Owner o where o.bin.id in :ids", Long.class)
                .setParameter("ids", ids).getResultList();
    }

    List<Long> remainderOf(Set<Hue> skip) {
        return em.createQuery("select b.id from Bin b where b.kind not in :skip", Long.class)
                .setParameter("skip", skip).getResultList();
    }

    List<Long> outsidePage(int limit) {
        List<Bin> page = em.createQuery("select b from Bin b order by b.id", Bin.class).setMaxResults(limit).getResultList();
        List<Long> ids = page.stream().map(Bin::id).toList();
        return em.createQuery("select o.id from Owner o where o.bin.id not in (:ids)", Long.class)
                .setParameter("ids", ids).getResultList();
    }

    void excludeChecked(List<Long> ids) {
        if (ids.size() > 100) {
            throw new IllegalArgumentException("at most 100 ids");
        }
        shun(ids);
    }

    private void shun(List<Long> ids) {
        em.createQuery("update Bin b set b.seen = false where b.id not in :ids").setParameter("ids", ids).executeUpdate();
    }

    void two(Request checked, Request unchecked) {
        if (checked.ids().size() > 100) {
            throw new IllegalArgumentException("at most 100 ids");
        }
        relabel(unchecked.ids());
    }

    private void relabel(List<Long> ids) {
        em.createQuery("update Bin b set b.label = '' where b.id in :ids").setParameter("ids", ids).executeUpdate();
    }

    void whenAny(List<Long> ids) {
        if (ids.size() > 0) {
            squash(ids);
        }
    }

    private void squash(List<Long> ids) {
        em.createQuery("update Bin b set b.size = 0 where b.id in :ids").setParameter("ids", ids).executeUpdate();
    }

    void logged(List<Long> ids) {
        if (ids.size() > 1000) {
            System.err.println("heaps");
        }
        prune(ids);
    }

    private void prune(List<Long> ids) {
        em.createQuery("delete from Bin b where b.empty = true and b.id in :ids").setParameter("ids", ids).executeUpdate();
    }

    void modest(List<Long> ids) {
        if (ids.size() <= MAX_IDS) {
            lid(ids);
        }
    }

    private void lid(List<Long> ids) {
        em.createQuery("update Bin b set b.lidded = true where b.id in :ids").setParameter("ids", ids).executeUpdate();
    }

    Set<Hue> hues() {
        return EnumSet.allOf(Hue.class);
    }

    List<Long> ofBatch(Tray tray) {
        return em.createQuery("select b.id from Bin b where b.id in :ids", Long.class)
                .setParameter("ids", tray.hues()).getResultList();
    }

    interface Tray {
        Set<Long> hues();
    }

    interface Almanac {
        List<Long> everyTag();

        List<List<Long>> partition(List<Long> all, int size);
    }

    record Bin(Long id, List<Long> items) {
    }
}

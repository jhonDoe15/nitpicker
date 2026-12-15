package shop.scope;

/** Switches tenant, region and currency for one piece of work. */
class Billing {
    void bill(String tenant, Runnable work) {
        String previous = Tenant.current();
        Tenant.setCurrent(tenant);
        Region.setCurrent("north");
        Currency.setCurrent("eur");
        try {
            work.run();
        } finally {
            Tenant.setCurrent(previous);
            Region.setCurrent((String) null);
            Currency.setCurrent(null);
        }
    }
}

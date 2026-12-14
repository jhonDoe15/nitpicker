package shop.web;

import shop.context.RequestContext;

/** Sets RequestContext.TENANT and removes it in a finally block: TENANT is not reported. */
public class TenantFilter {
    public void handle(String tenant, Runnable chain) {
        RequestContext.TENANT.set(tenant);
        try {
            chain.run();
        } finally {
            RequestContext.TENANT.remove();
        }
    }
}

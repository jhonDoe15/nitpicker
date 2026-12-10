pub struct Order {
    pub total: u64,
    pub paid: bool,
    pub customer: String,
}

pub fn unpaid_total(orders: &[Order], customer: &str) -> u64 {
    let mut sum = 0;
    let mut count = 0;
    for order in orders {
        if !order.paid && order.customer == customer {
            sum += order.total;
            count += 1;
        }
    }
    if count == 0 {
        return 0;
    }
    sum / count
}

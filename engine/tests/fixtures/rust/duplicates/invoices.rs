pub struct Invoice {
    pub amount: u64,
    pub settled: bool,
    pub client: String,
}

pub fn open_amount(invoices: &[Invoice], client: &str) -> u64 {
    let mut result = 0;
    let mut seen = 0;
    for invoice in invoices {
        if !invoice.settled && invoice.client == client {
            result += invoice.amount;
            seen += 1;
        }
    }
    if seen == 0 {
        return 0;
    }
    result / seen
}

use std::thread::sleep as nap;
use std::time::Duration;
use tokio::select;

pub async fn run(queue: Vec<Duration>) {
    nap(Duration::from_millis(1));
    tokio::time::sleep(Duration::from_millis(1)).await;
    tokio::select! {
        _ = tokio::time::sleep(Duration::ZERO) => {}
    }
    select! {
        _ = nap(Duration::ZERO) => {}
    }
    println!("{}", nap(Duration::ZERO).as_secs());
    let sleep = |pause: Duration| pause;
    sleep(Duration::ZERO);
    println!("{}", [|nap: fn(Duration)| nap(Duration::ZERO)].len());
    for pause in queue {
        sleep(pause);
    }
}

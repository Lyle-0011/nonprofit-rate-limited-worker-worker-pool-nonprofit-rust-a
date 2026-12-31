use nonprofit_worker::run;

fn main() {
    let queue = std::env::var("NONPROFIT_QUEUE").unwrap_or_else(|_| "nonprofit-jobs".into());
    if let Err(error) = run(&queue, 5) {
        eprintln!("worker stopped: {error}");
        std::process::exit(1);
    }
}

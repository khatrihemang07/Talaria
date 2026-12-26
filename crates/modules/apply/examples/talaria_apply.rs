//! `talaria-apply` for the browser tests, as the app is for real sessions.

fn main() {
    std::process::exit(talaria_apply::command(std::env::args().skip(2)));
}

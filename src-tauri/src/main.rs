//! Desktop entry point; the app lives in the library so Android can share it.

fn main() {
    // An Auto Apply session drives its page through this program. Answered before anything of the
    // app starts: no window, no plugin, no second instance.
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    {
        let mut args = std::env::args().skip(1);
        if args.next().as_deref() == Some("talaria-apply") {
            std::process::exit(talaria_apply::command(args));
        }
    }
    talaria_lib::run();
}

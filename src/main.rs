#![windows_subsystem = "windows"]

fn main() {
    #[cfg(windows)]
    {
        use limen::platform::windows::system;
        system::set_dpi_aware();
        // A second start has already called the first one by now.
        let Some(_single) = system::SingleInstance::acquire() else { return };
        limen::shell::run();
    }
}

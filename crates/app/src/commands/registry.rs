//! The macro that registers the console's commands from one list, and names the same commands
//! for the test that holds them equal to the ones the console calls, so the two can't differ.

/// The name the console calls a command by: the last segment of its path, as Tauri registers it.
#[cfg(test)]
macro_rules! command_name {
    ($command:ident) => {
        stringify!($command)
    };
    ($module:ident $($rest:ident)+) => {
        command_name!($($rest)+)
    };
}

/// Registers the commands it's given in `handler`, and names the same ones in `COMMANDS`, which
/// a test holds equal to the names the console calls.
macro_rules! commands {
    ($($head:ident $(:: $tail:ident)*),* $(,)?) => {
        /// Every command the console window may call, so a new command is registered beside
        /// the others, here.
        pub fn handler<R: tauri::Runtime>(
        ) -> impl Fn(tauri::ipc::Invoke<R>) -> bool + Send + Sync + 'static {
            tauri::generate_handler![$($head $(:: $tail)*),*]
        }

        /// The name of each command in `handler`, in the same order.
        #[cfg(test)]
        const COMMANDS: &[&str] = &[$(command_name!($head $($tail)*)),*];
    };
}

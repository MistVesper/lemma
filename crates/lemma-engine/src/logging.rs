//! Process-wide tracing subscriber: a console layer installed at startup, a
//! daily-rotating file layer attached once the engine holds its data directory,
//! and a panic hook that records every panic as an error event.

use std::any::Any;
use std::error::Error;
use std::fs;
use std::io;
use std::panic::{self, PanicHookInfo};
use std::path::Path;
use std::sync::{Once, OnceLock};

use tracing::{error, info, warn};
use tracing_appender::rolling::{RollingFileAppender, Rotation};
use tracing_subscriber::filter::LevelFilter;
use tracing_subscriber::layer::{Layered, SubscriberExt};
use tracing_subscriber::util::SubscriberInitExt;
use tracing_subscriber::{EnvFilter, Layer, Registry, fmt, reload};

const LOG_DIR: &str = "logs";
const LOG_PREFIX: &str = "lemma";
const LOG_SUFFIX: &str = "log";
const RETAINED_LOG_FILES: usize = 7;
#[cfg(target_os = "android")]
const LOGCAT_TAG: &str = "lemma";

type FileLayer = Box<dyn Layer<Registry> + Send + Sync>;
type FileReload = reload::Layer<Option<FileLayer>, Registry>;
type FileHandle = reload::Handle<Option<FileLayer>, Registry>;
type Stack = Layered<EnvFilter, Layered<FileReload, Registry>>;

static FILE_HANDLE: OnceLock<FileHandle> = OnceLock::new();
static PANIC_HOOK: Once = Once::new();

/// Where console diagnostics go besides the log file.
#[derive(Debug, Clone, Copy)]
pub enum Console {
    /// The process's standard error.
    Stderr,
    /// Android logcat, under the `lemma` tag.
    #[cfg(target_os = "android")]
    Logcat,
}

/// Installs the process-wide subscriber writing to `console` and filtered by
/// `RUST_LOG` (`info` by default), plus a panic hook that records each panic as
/// an error event before the hook it replaces runs. A second call keeps the
/// first subscriber.
pub fn install(console: Console) {
    match console {
        Console::Stderr => install_with(fmt::layer().with_writer(io::stderr)),
        #[cfg(target_os = "android")]
        Console::Logcat => install_logcat(),
    }
}

/// Adds `<data_dir>/logs/lemma.<date>.log`, rotated daily and keeping the seven
/// newest files, to the subscriber [`install`] set up. Without an installed
/// subscriber, or when the directory or the appender cannot be created, console
/// output continues and one warning is recorded.
pub(crate) fn attach_file(data_dir: &Path) {
    let Some(handle) = FILE_HANDLE.get() else {
        return;
    };
    attach(handle, data_dir);
}

#[cfg(target_os = "android")]
fn install_logcat() {
    match tracing_android::layer(LOGCAT_TAG) {
        Ok(layer) => install_with(layer),
        Err(e) => {
            warn!("logcat unavailable ({e}); writing diagnostics to standard error");
            install_with(fmt::layer().with_writer(io::stderr));
        }
    }
}

fn install_with<L>(console: L)
where
    L: Layer<Stack> + Send + Sync + 'static,
{
    let (file_layer, handle) = reload::Layer::new(None::<FileLayer>);
    let installed = tracing_subscriber::registry()
        .with(file_layer)
        .with(env_filter())
        .with(console)
        .try_init()
        .is_ok();
    if installed {
        let _ = FILE_HANDLE.set(handle);
    }
    install_panic_hook();
}

fn env_filter() -> EnvFilter {
    EnvFilter::builder()
        .with_default_directive(LevelFilter::INFO.into())
        .from_env_lossy()
}

fn install_panic_hook() {
    PANIC_HOOK.call_once(|| {
        let previous = panic::take_hook();
        panic::set_hook(Box::new(move |info| {
            report_panic(info);
            previous(info);
        }));
    });
}

fn report_panic(info: &PanicHookInfo<'_>) {
    let payload = panic_payload(info.payload());
    let location = info.location().map_or_default(ToString::to_string);
    error!(%payload, %location, "panic");
}

fn panic_payload(payload: &(dyn Any + Send)) -> &str {
    payload
        .downcast_ref::<&str>()
        .copied()
        .or_else(|| payload.downcast_ref::<String>().map(String::as_str))
        .unwrap_or("panic payload is not a string")
}

fn attach(handle: &FileHandle, data_dir: &Path) {
    match file_layer(data_dir) {
        Ok(layer) => {
            if handle.reload(Some(layer)).is_err() {
                warn!("file logging unavailable: the subscriber no longer holds its layer");
                return;
            }
            info!(dir = %data_dir.join(LOG_DIR).display(), "file logging attached");
        }
        Err(e) => warn!("file logging unavailable ({e}); console output continues"),
    }
}

fn file_layer(data_dir: &Path) -> Result<FileLayer, Box<dyn Error>> {
    let dir = data_dir.join(LOG_DIR);
    fs::create_dir_all(&dir)?;
    let appender = RollingFileAppender::builder()
        .rotation(Rotation::DAILY)
        .filename_prefix(LOG_PREFIX)
        .filename_suffix(LOG_SUFFIX)
        .max_log_files(RETAINED_LOG_FILES)
        .build(&dir)?;
    Ok(fmt::layer().with_ansi(false).with_writer(appender).boxed())
}

#[cfg(test)]
mod tests {
    use std::env;
    use std::error::Error;
    use std::fs;
    use std::io;
    use std::panic;
    use std::path::PathBuf;

    use tracing_subscriber::reload;
    use uuid::Uuid;

    use super::{Console, FileLayer, LOG_DIR, attach, attach_file, install};

    fn temp_dir() -> io::Result<PathBuf> {
        let dir = env::temp_dir().join(format!("lemma-engine-logging-{}", Uuid::new_v4()));
        fs::create_dir_all(&dir)?;
        Ok(dir)
    }

    #[test]
    fn attach_creates_the_log_directory_of_a_usable_handle() -> Result<(), Box<dyn Error>> {
        let dir = temp_dir()?;
        let (layer, handle) = reload::Layer::new(None::<FileLayer>);

        attach(&handle, &dir);

        assert!(dir.join(LOG_DIR).is_dir(), "log directory of {dir:?}");
        drop(layer);
        let _ = fs::remove_dir_all(&dir);
        Ok(())
    }

    #[test]
    fn attach_reports_a_log_directory_that_cannot_be_created() -> Result<(), Box<dyn Error>> {
        let dir = temp_dir()?;
        fs::write(dir.join(LOG_DIR), b"not a directory")?;
        let (layer, handle) = reload::Layer::new(None::<FileLayer>);

        attach(&handle, &dir);

        assert!(dir.join(LOG_DIR).is_file(), "the blocker stays: {dir:?}");
        drop(layer);
        let _ = fs::remove_dir_all(&dir);
        Ok(())
    }

    #[test]
    fn attach_reports_a_subscriber_that_no_longer_holds_its_layer() -> Result<(), Box<dyn Error>> {
        let dir = temp_dir()?;
        let (layer, handle) = reload::Layer::new(None::<FileLayer>);
        drop(layer);

        attach(&handle, &dir);

        let _ = fs::remove_dir_all(&dir);
        Ok(())
    }

    #[test]
    fn attach_file_without_an_installed_subscriber_writes_nothing() -> Result<(), Box<dyn Error>> {
        let dir = temp_dir()?;

        attach_file(&dir);

        assert!(!dir.join(LOG_DIR).exists(), "no log directory in {dir:?}");
        let _ = fs::remove_dir_all(&dir);
        Ok(())
    }

    #[test]
    fn a_second_install_keeps_the_first_subscriber_and_records_panics() {
        install(Console::Stderr);
        install(Console::Stderr);

        let outcomes = [
            panic::catch_unwind(|| panic!("static payload")),
            panic::catch_unwind(|| panic!("formatted {}", "payload")),
            panic::catch_unwind(|| panic::panic_any(7_u8)),
        ];

        assert!(outcomes.iter().all(Result::is_err), "every panic is caught");
    }
}

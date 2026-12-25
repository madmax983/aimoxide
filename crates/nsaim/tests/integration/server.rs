//! Boots a server with the messenger in a temporary home.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;

use nsd::{NsError, Nsd, NsdOptions};

use crate::client::{Browser, Person};

/// The header the test server trusts for client addresses, so that people do
/// not share one address's rate limits.
pub(crate) const ADDRESS_HEADER: &str = "X-Test-Address";

const BOT: &str = r#"
namespace eval aimbot {}
proc aimbot::reply {from text} {
    if {[string match "loud *" [string tolower $text]]} { return [string toupper $text] }
    switch -- $text {
        empty   { return "" }
        long    { return [string repeat x 5000] }
        broken  { error "cannot answer $text" }
        people  { return "[aim count] with [aim online]" }
        default { return "$from said: $text" }
    }
}
"#;

pub(crate) struct Options {
    /// More parameters of the module.
    pub(crate) module: &'static str,
    /// More parameters of the driver.
    pub(crate) driver: &'static str,
    /// The Tcl library of the module.
    pub(crate) bot: &'static str,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            module: "",
            driver: "",
            bot: BOT,
        }
    }
}

pub(crate) struct Server {
    nsd: Option<Nsd>,
    home: Arc<tempfile::TempDir>,
    pub(crate) port: u16,
}

impl Server {
    pub(crate) fn start() -> Self {
        Self::with(&Options::default())
    }

    /// With more parameters of the module.
    pub(crate) fn with_module(module: &'static str) -> Self {
        Self::with(&Options {
            module,
            ..Options::default()
        })
    }

    pub(crate) fn with(options: &Options) -> Self {
        let home = tempfile::tempdir().unwrap();
        Self::start_in(Arc::new(home), options).unwrap()
    }

    pub(crate) fn start_in(
        home: Arc<tempfile::TempDir>,
        options: &Options,
    ) -> Result<Self, NsError> {
        nsd::init_tcl::install_home(home.path(), true)?;
        let library = home.path().join("modules/tcl/nsaim");
        std::fs::create_dir_all(&library)?;
        std::fs::write(library.join("bot.tcl"), options.bot)?;
        let pages = home.path().join("servers/s1/pages");
        std::fs::create_dir_all(&pages)?;
        std::fs::write(pages.join("index.html"), "<p>hello")?;
        std::fs::write(pages.join("count.adp"), "<%= [aim count] %> online")?;
        let config = format!(
            "
ns_section ns/parameters
ns_param home {home}
ns_param shutdowntimeout 5
ns_section ns/servers
ns_param s1 {{Test Server}}
ns_section ns/server/s1
ns_param directoryfile index.html
ns_param maxthreads 4
ns_section ns/server/s1/adp
ns_param map /*.adp
ns_section ns/server/s1/modules
ns_param nssock nssock.so
ns_param nsaim nsaim.so
ns_section ns/server/s1/module/nssock
ns_param port 0
ns_param address 127.0.0.1
ns_param hostname localhost
ns_param keepwait 2
{driver}
ns_section ns/server/s1/module/nsaim
ns_param clientipheader {ADDRESS_HEADER}
{module}
",
            home = home.path().display(),
            driver = options.driver,
            module = options.module,
        );
        let mut nsd_options = NsdOptions::from_text(&config);
        nsd_options.log_memory = true;
        nsd_options.modules.register("nsaim", Arc::new(nsaim::init));
        let nsd = Nsd::new(nsd_options)?;
        nsd.start()?;
        let port = nsd.drivers()[0].info.port();
        Ok(Self {
            nsd: Some(nsd),
            home,
            port,
        })
    }

    /// A new browser at an address of its own.
    pub(crate) fn browser(&self) -> Browser {
        static NEXT: AtomicU32 = AtomicU32::new(1);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let address = std::net::Ipv4Addr::from_bits(0x0a00_0000 + n);
        Browser::new(self.port, address.to_string())
    }

    /// Someone who has registered and signed on, without a stream.
    pub(crate) fn person(&self, name: &str) -> Person {
        let browser = self.browser();
        browser.register(name).ok();
        browser.sign_on(name).ok();
        Person::new(browser, name)
    }

    /// Evaluates Tcl as a page would.
    pub(crate) fn tcl(&self, script: &str) -> Result<String, String> {
        let nsd = self.nsd.as_ref().unwrap();
        nsd::interp::with_interp(&nsd.servers[0], |interp| interp.eval(script))
            .unwrap()
            .map_err(|e| e.message)
    }

    /// Runs SQL behind the server's back.
    pub(crate) fn sql(&self, sql: &str) {
        let db = rusqlite::Connection::open(self.database()).unwrap();
        db.busy_timeout(std::time::Duration::from_secs(5)).unwrap();
        db.execute_batch(sql).unwrap();
    }

    pub(crate) fn database(&self) -> PathBuf {
        self.home.path().join("aim.db")
    }

    pub(crate) fn home(&self) -> Arc<tempfile::TempDir> {
        Arc::clone(&self.home)
    }

    pub(crate) fn log(&self) -> String {
        self.nsd.as_ref().unwrap().global.log.captured().join("\n")
    }

    pub(crate) fn stop(&mut self) {
        if let Some(nsd) = self.nsd.take() {
            nsd.shutdown();
        }
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.stop();
    }
}

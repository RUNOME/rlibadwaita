//! Sends the wish of a second start to the window of a program that is open already.

use std::{
    collections::HashMap,
    env,
    sync::{Arc, Mutex, PoisonError},
    thread,
    time::Duration,
};

use futures::{
    StreamExt,
    channel::mpsc::{UnboundedReceiver, UnboundedSender, unbounded},
};
use rtk::window::{Request, Ui, Waker};
use tracing::{debug, warn};
use zbus::{
    Connection, OwnedVariant, Variant,
    connection::Builder,
    fdo::{DBusProxy, RequestNameFlags},
};

/// A window that does not answer for so long is left alone.
const ANSWER_TIMEOUT: Duration = Duration::from_secs(2);
const START_TOKEN: &str = "XDG_ACTIVATION_TOKEN";
/// What desktops call the token between programs.
const TOKEN_KEY: &str = "activation-token";

/// What a second start of the program was for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Wish {
    /// The window only comes to the front.
    Show,
    /// The addresses of files to open.
    Open(Vec<String>),
    /// Something else the program knows, with its details.
    Do(String, Vec<String>),
}

struct Arrival {
    wish: Wish,
    token: Option<String>,
}

type Platform = HashMap<String, OwnedVariant>;

#[zbus::proxy(interface = "org.freedesktop.Application")]
trait Application {
    #[zbus(no_autostart)]
    fn activate(&self, platform: HashMap<&str, Variant<'_>>) -> zbus::Result<()>;
    #[zbus(no_autostart)]
    fn open(&self, uris: &[String], platform: HashMap<&str, Variant<'_>>) -> zbus::Result<()>;
    #[zbus(no_autostart)]
    fn activate_action(
        &self,
        name: &str,
        details: Vec<Variant<'_>>,
        platform: HashMap<&str, Variant<'_>>,
    ) -> zbus::Result<()>;
}

/// Takes wishes from the bus for the window.
struct Receiver {
    arrivals: Arc<Mutex<Vec<Arrival>>>,
    waker: Waker,
}

impl Receiver {
    fn take(&self, wish: Wish, mut platform: Platform) {
        let token = platform
            .remove(TOKEN_KEY)
            .and_then(|token| String::try_from(token).ok());
        let mut arrivals = self.arrivals.lock().unwrap_or_else(PoisonError::into_inner);
        arrivals.push(Arrival { wish, token });
        self.waker.wake();
    }
}

#[zbus::interface(name = "org.freedesktop.Application")]
impl Receiver {
    fn activate(&self, platform: Platform) {
        self.take(Wish::Show, platform);
    }

    fn open(&self, uris: Vec<String>, platform: Platform) {
        self.take(Wish::Open(uris), platform);
    }

    fn activate_action(&self, name: String, details: Vec<OwnedVariant>, platform: Platform) {
        let details = details.into_iter().filter_map(|detail| String::try_from(detail).ok());
        self.take(Wish::Do(name, details.collect()), platform);
    }
}

/// Returns the place of a program on the bus, which follows from its name.
fn path_of(name: &str) -> String {
    format!("/{}", name.replace('.', "/"))
}

async fn send(name: &str, wish: &Wish) -> zbus::Result<()> {
    let bus = Builder::session().method_timeout(ANSWER_TIMEOUT).build().await?;
    let window = ApplicationProxy::builder(&bus)
        .destination(name)
        .path(path_of(name))
        .build()
        .await?;
    let token = env::var(START_TOKEN).ok();
    let platform = token
        .map(|token| (TOKEN_KEY, Variant::from(token)))
        .into_iter()
        .collect();
    match wish {
        Wish::Show => window.activate(platform).await,
        Wish::Open(uris) => window.open(uris, platform).await,
        Wish::Do(action, details) => {
            let details = details.iter().map(|detail| Variant::from(detail.as_str())).collect();
            window.activate_action(action, details, platform).await
        }
    }
}

/// Gives a wish to the open window of a program and returns whether there is one.
pub fn hand_over(name: &str, wish: &Wish) -> bool {
    let sent = zbus::block_on(send(name, wish));
    if let Err(error) = &sent {
        debug!(%error, name, "No open window takes the wish");
    }
    sent.is_ok()
}

/// Makes a window the one that gets the wishes of later starts.
pub struct SingleWindow {
    arrivals: Arc<Mutex<Vec<Arrival>>>,
    /// Tells that the user went to this window, which makes it the receiver.
    uses: UnboundedSender<()>,
    was_active: bool,
}

/// Offers the window on the bus and takes the name of the program whenever the window is used.
async fn serve(name: String, receiver: Receiver, mut uses: UnboundedReceiver<()>) -> zbus::Result<()> {
    let bus = Connection::session().await?;
    bus.object_server().at(path_of(&name), receiver).await?;
    let names = DBusProxy::new(&bus).await?;
    // A window that lost the name waits in line for it, in case the other one closes.
    let flags = RequestNameFlags::ALLOW_REPLACEMENT | RequestNameFlags::REPLACE_EXISTING;
    while uses.next().await.is_some() {
        names.request_name(name.as_str().try_into()?, flags).await?;
    }
    Ok(())
}

impl SingleWindow {
    pub fn start(name: &str, waker: Waker) -> Self {
        let arrivals = Arc::default();
        let receiver = Receiver {
            arrivals: Arc::clone(&arrivals),
            waker,
        };
        let (uses, uses_seen) = unbounded();
        let served = name.to_owned();
        let work = move || {
            if let Err(error) = zbus::block_on(serve(served, receiver, uses_seen)) {
                debug!(%error, "Later starts of the program open their own windows");
            }
        };
        if let Err(error) = thread::Builder::new().name("wishes".to_owned()).spawn(work) {
            warn!(%error, "Later starts of the program open their own windows");
        }
        let window = Self {
            arrivals,
            uses,
            was_active: false,
        };
        window.take_name();
        window
    }

    fn take_name(&self) {
        if self.uses.unbounded_send(()).is_err() {
            debug!("The bus is gone");
        }
    }

    /// Brings the window to the front for new wishes and returns them.
    pub fn follow(&mut self, ui: &mut Ui) -> Vec<Wish> {
        let is_active = ui.window.is_active;
        if is_active && !self.was_active {
            self.take_name();
        }
        self.was_active = is_active;
        let arrivals = std::mem::take(&mut *self.arrivals.lock().unwrap_or_else(PoisonError::into_inner));
        let mut wishes = Vec::new();
        for Arrival { wish, token } in arrivals {
            if let Some(token) = token {
                ui.request(Request::ComeToFront(token));
            }
            wishes.push(wish);
        }
        wishes
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_place_on_the_bus_follows_from_the_name() {
        assert_eq!(path_of("org.runome.TextEditor"), "/org/runome/TextEditor");
    }

    #[test]
    fn wishes_reach_the_receiver_with_their_token() {
        let arrivals: Arc<Mutex<Vec<Arrival>>> = Arc::default();
        let receiver = Receiver {
            arrivals: Arc::clone(&arrivals),
            waker: Waker::without_window().expect("there is a pipe"),
        };
        let token = OwnedVariant::try_from(Variant::from("abc")).expect("texts can be owned");
        receiver.activate_action("page".to_owned(), vec![token.clone()], HashMap::new());
        receiver.open(
            vec!["file:///a".to_owned()],
            HashMap::from([(TOKEN_KEY.to_owned(), token)]),
        );
        let arrivals = arrivals.lock().expect("no test failed");
        let page = Wish::Do("page".to_owned(), vec!["abc".to_owned()]);
        assert_eq!((&arrivals[0].wish, &arrivals[0].token), (&page, &None));
        assert_eq!(arrivals[1].token.as_deref(), Some("abc"));
    }
}

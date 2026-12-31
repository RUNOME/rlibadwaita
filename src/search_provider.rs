//! Lets the search of the desktop find things of a program that is not open.

use std::{
    collections::HashMap,
    io,
    process::Command,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
        mpsc::{Receiver, Sender, channel},
    },
    thread,
    time::Duration,
};

use futures::{StreamExt, channel::oneshot};
use rtk::apps::start;
use tracing::{debug, warn};
use zbus::{MessageStream, Variant, connection::Builder};

/// The program ends when nobody searched for so long.
const QUIET_TIME: Duration = Duration::from_secs(60);
const START_TOKEN: &str = "XDG_ACTIVATION_TOKEN";

/// How a result looks.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Description {
    pub title: String,
    pub text: String,
    /// The name of an icon.
    pub icon: String,
}

/// The things that a program knows.
pub trait SearchSource: Send + Sync + 'static {
    /// Returns the names of all results, or stops early when nobody wants them any more.
    fn find(&self, words: &[String], is_wanted: &dyn Fn() -> bool) -> Vec<String>;
    fn describe(&self, result: &str) -> Option<Description>;
    /// Returns the program that shows a result.
    fn command(&self, result: &str) -> io::Result<Command>;
    /// Returns the program that shows everything that fits.
    fn command_for_all(&self, words: &[String]) -> io::Result<Command>;
}

/// What decides how long the program runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Sign {
    /// Somebody searches or opens a result.
    Use,
    /// The session is over.
    End,
}

/// What both ways to ask have in common.
struct Desk<S> {
    source: S,
    /// Counts the searches, of which only the last one matters.
    latest: AtomicU64,
    /// Tells that somebody uses the program.
    signs: Sender<Sign>,
}

impl<S: SearchSource> Desk<S> {
    fn note_use(&self) {
        if self.signs.send(Sign::Use).is_err() {
            debug!("The program is about to end");
        }
    }

    /// Searches in a thread, because the bus has to stay free for a newer question.
    async fn find(self: &Arc<Self>, words: Vec<String>) -> Vec<String> {
        self.note_use();
        let number = self.latest.fetch_add(1, Ordering::Relaxed) + 1;
        let (sender, found) = oneshot::channel();
        let desk = Arc::clone(self);
        let work = move || {
            let results = desk
                .source
                .find(&words, &|| desk.latest.load(Ordering::Relaxed) == number);
            if sender.send(results).is_err() {
                debug!("Nobody waits for the results any more");
            }
        };
        if let Err(error) = thread::Builder::new().name("find".to_owned()).spawn(work) {
            warn!(%error, "Nothing can be looked for");
        }
        found.await.unwrap_or_default()
    }

    fn open(&self, command: io::Result<Command>, token: Option<&str>) {
        self.note_use();
        let started = command.and_then(|mut command| {
            match token {
                Some(token) => command.env(START_TOKEN, token),
                None => command.env_remove(START_TOKEN),
            };
            start(&mut command)
        });
        if let Err(error) = started {
            warn!(%error, "A result cannot be opened");
        }
    }
}

/// Answers the search of every desktop that knows the interface.
struct Results<S>(Arc<Desk<S>>);

#[zbus::interface(name = "org.gnome.Shell.SearchProvider2")]
impl<S: SearchSource> Results<S> {
    async fn get_initial_result_set(&self, words: Vec<String>) -> Vec<String> {
        self.0.find(words).await
    }

    async fn get_subsearch_result_set(&self, _previous: Vec<String>, words: Vec<String>) -> Vec<String> {
        self.0.find(words).await
    }

    fn get_result_metas(&self, results: Vec<String>) -> Vec<HashMap<&'static str, Variant<'static>>> {
        self.0.note_use();
        let describe = |result: String| {
            let description = self.0.source.describe(&result)?;
            Some(HashMap::from([
                ("id", result.into()),
                ("name", description.title.into()),
                ("description", description.text.into()),
                ("gicon", description.icon.into()),
            ]))
        };
        results.into_iter().filter_map(describe).collect()
    }

    fn activate_result(&self, result: &str, _words: Vec<String>, _timestamp: u32) {
        self.0.open(self.0.source.command(result), None);
    }

    fn launch_search(&self, words: Vec<String>, _timestamp: u32) {
        self.0.open(self.0.source.command_for_all(&words), None);
    }
}

/// Opens results with the token of the desktop, so that their windows come to the front.
struct ResultWindows<S>(Arc<Desk<S>>);

#[zbus::interface(name = "org.runome.SearchProvider")]
impl<S: SearchSource> ResultWindows<S> {
    fn activate_result(&self, result: &str, _words: Vec<String>, token: &str) {
        self.0.open(self.0.source.command(result), Some(token));
    }

    fn launch_search(&self, words: Vec<String>, token: &str) {
        self.0.open(self.0.source.command_for_all(&words), Some(token));
    }
}

fn wait_until_quiet(signs: &Receiver<Sign>) {
    while signs.recv_timeout(QUIET_TIME) == Ok(Sign::Use) {}
}

/// Follows the bus until it is gone.
async fn wait_for_end(bus: zbus::Connection, signs: Sender<Sign>) {
    let mut messages = MessageStream::from(bus);
    while messages.next().await.is_some_and(|message| message.is_ok()) {}
    if signs.send(Sign::End).is_err() {
        debug!("The program ends already");
    }
}

async fn connect<S: SearchSource>(
    bus: Builder<'_>,
    path: &str,
    source: S,
) -> zbus::Result<(zbus::Connection, Receiver<Sign>)> {
    let (signs, seen) = channel();
    let ends = signs.clone();
    let desk = Arc::new(Desk {
        source,
        latest: AtomicU64::new(0),
        signs,
    });
    let bus = bus
        .serve_at(path, Results(Arc::clone(&desk)))
        .serve_at(path, ResultWindows(desk))
        .build()
        .await?;
    let followed = bus.clone();
    thread::Builder::new()
        .name("bus".to_owned())
        .spawn(move || zbus::block_on(wait_for_end(followed, ends)))?;
    Ok((bus, seen))
}

/// Answers searches until nobody asks any more.
pub fn serve(name: &str, path: &str, source: impl SearchSource) -> zbus::Result<()> {
    let (bus, signs) = zbus::block_on(connect(Builder::session().name(name), path, source))?;
    wait_until_quiet(&signs);
    // The desktop starts the program again when it needs it after this.
    if let Err(error) = zbus::block_on(bus.release_name(name)) {
        debug!(%error, "The bus is gone already");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::os::unix::net::UnixStream;

    use super::*;

    struct Fruits;

    impl SearchSource for Fruits {
        fn find(&self, words: &[String], is_wanted: &dyn Fn() -> bool) -> Vec<String> {
            let fits = |fruit: &&&str| is_wanted() && words.iter().all(|word| fruit.contains(word.as_str()));
            ["apple", "pear"]
                .iter()
                .filter(fits)
                .map(|fruit| (*fruit).to_owned())
                .collect()
        }

        fn describe(&self, result: &str) -> Option<Description> {
            (result == "pear").then(|| Description {
                title: "Pear".to_owned(),
                ..Description::default()
            })
        }

        fn command(&self, _: &str) -> io::Result<Command> {
            Err(io::ErrorKind::NotFound.into())
        }

        fn command_for_all(&self, _: &[String]) -> io::Result<Command> {
            Err(io::ErrorKind::NotFound.into())
        }
    }

    #[test]
    fn a_program_answers_what_it_knows() {
        const PATH: &str = "/org/example/Fruits";
        const INTERFACE: &str = "org.gnome.Shell.SearchProvider2";
        let (ours, theirs) = UnixStream::pair().expect("sockets are available");
        let server = thread::spawn(move || {
            let bus = Builder::unix_stream(ours).server(zbus::Guid::generate()).p2p();
            zbus::block_on(connect(bus, PATH, Fruits)).expect("the program is on the bus")
        });
        let bus = zbus::block_on(Builder::unix_stream(theirs).p2p().build()).expect("the bus is there");
        let (_server, signs) = server.join().expect("the program runs");
        let ask = |method: &str, words: &[&str]| {
            zbus::block_on(bus.call_method(None::<&str>, PATH, Some(INTERFACE), method, &(words,)))
                .expect("the program answers")
        };
        let found = ask("GetInitialResultSet", &["p", "ea"]);
        let found: Vec<String> = found.body().deserialize().expect("the answer is a list");
        assert_eq!(found, ["pear"]);
        let described = ask("GetResultMetas", &["pear", "stone"]);
        let body = described.body();
        let described: Vec<HashMap<String, Variant>> = body.deserialize().expect("the answer is a list");
        assert_eq!(described.len(), 1);
        assert_eq!(described[0]["name"], Variant::from("Pear"));
        zbus::block_on(bus.close()).expect("the bus can be closed");
        assert!(signs.iter().any(|sign| sign == Sign::End));
    }
}

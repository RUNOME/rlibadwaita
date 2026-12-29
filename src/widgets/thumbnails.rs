//! Small versions of the user's pictures, read in the background.

use std::{
    collections::HashMap,
    io,
    path::{Path, PathBuf},
    rc::Rc,
    sync::mpsc::{Receiver, Sender, channel},
    thread,
    time::SystemTime,
};

use rtk::{Pixmap, icons::load_thumbnail, window::Waker};

const MAX_PICTURES: usize = 600;

type Key = (PathBuf, Option<SystemTime>, u32);

pub struct Thumbnails {
    /// Pictures that are being read or cannot be read are empty.
    pictures: HashMap<Key, Option<Rc<Pixmap>>>,
    wanted: Sender<Key>,
    results: Receiver<(Key, Option<Pixmap>)>,
}

impl Thumbnails {
    pub fn start(waker: Waker) -> io::Result<Self> {
        let (wanted, requests) = channel::<Key>();
        let (sender, results) = channel();
        thread::Builder::new().name("pictures".to_owned()).spawn(move || {
            for key in requests {
                let picture = load_thumbnail(&key.0, key.2);
                if sender.send((key, picture)).is_err() {
                    break;
                }
                waker.wake();
            }
        })?;
        Ok(Self {
            pictures: HashMap::new(),
            wanted,
            results,
        })
    }

    /// Takes in the pictures that are ready.
    pub fn update(&mut self) {
        for (key, picture) in self.results.try_iter() {
            self.pictures.insert(key, picture.map(Rc::new));
        }
        if self.pictures.len() > MAX_PICTURES {
            self.pictures.clear();
        }
    }

    /// Returns a small picture of a file, or nothing until it is ready.
    pub fn get(&mut self, file: &Path, changed_at: Option<SystemTime>, longest_px: u32) -> Option<Rc<Pixmap>> {
        let key = (file.to_owned(), changed_at, longest_px);
        if let Some(picture) = self.pictures.get(&key) {
            return picture.clone();
        }
        if self.wanted.send(key.clone()).is_ok() {
            self.pictures.insert(key, None);
        }
        None
    }
}

use std::{
    fs::{File, OpenOptions},
    io::Write,
    path::Path,
    time::Instant,
};

pub struct Logger {
    file: Option<File>,
    started: Instant,
}

impl Logger {
    pub fn new(path: &Path) -> Self {
        let file = OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .open(path)
            .ok();

        Self {
            file,
            started: Instant::now(),
        }
    }

    pub fn line(&mut self, message: impl AsRef<str>) {
        let Some(file) = self.file.as_mut() else {
            return;
        };

        let _ = writeln!(
            file,
            "[{:>6} ms] {}",
            self.started.elapsed().as_millis(),
            message.as_ref()
        );
        let _ = file.flush();
    }
}

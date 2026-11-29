//! Journal système en mémoire : anneau borné, partagé sans coût entre l'UI et
//! les tâches réseau.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

const CAPACITY: usize = 400;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    System,
    Net,
    Warn,
    Error,
}

impl Level {
    pub fn tag(self) -> &'static str {
        match self {
            Level::System => "SYS",
            Level::Net => "NET",
            Level::Warn => "WRN",
            Level::Error => "ERR",
        }
    }
}

#[derive(Debug, Clone)]
pub struct Line {
    pub at: String,
    pub level: Level,
    pub text: String,
}

#[derive(Debug, Clone)]
pub struct Log {
    lines: Arc<Mutex<VecDeque<Line>>>,
}

impl Default for Log {
    fn default() -> Self {
        Self::new()
    }
}

impl Log {
    pub fn new() -> Self {
        Self {
            lines: Arc::new(Mutex::new(VecDeque::with_capacity(32))),
        }
    }

    pub fn push(&self, level: Level, text: impl Into<String>) {
        let line = Line {
            at: crate::core::hms(crate::core::unix_now()),
            level,
            text: text.into(),
        };
        if let Ok(mut lines) = self.lines.lock() {
            if lines.len() == CAPACITY {
                lines.pop_front();
            }
            lines.push_back(line);
        }
    }

    /// Copie bornée pour l'affichage (max 400 lignes, ~40 Ko).
    pub fn snapshot(&self) -> Vec<Line> {
        self.lines
            .lock()
            .map(|l| l.iter().cloned().collect())
            .unwrap_or_default()
    }

    pub fn len(&self) -> usize {
        self.lines.lock().map(|l| l.len()).unwrap_or(0)
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn clear(&self) {
        if let Ok(mut l) = self.lines.lock() {
            l.clear();
        }
    }
}

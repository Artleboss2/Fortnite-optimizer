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

#[derive(Debug, Clone)]
#[allow(dead_code)]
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
}

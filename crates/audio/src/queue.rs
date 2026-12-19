//! Plain playlist queue: an ordered list of local files plus the current position.

use std::path::{Path, PathBuf};

/// File extensions the player can decode (via kira/symphonia).
pub const SUPPORTED_EXTENSIONS: [&str; 6] = ["mp3", "ogg", "flac", "wav", "mp4", "m4a"];

/// Returns `true` if `path` has a supported audio extension (case-insensitive).
pub fn is_supported_audio(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|e| {
            SUPPORTED_EXTENSIONS
                .iter()
                .any(|s| s.eq_ignore_ascii_case(e))
        })
        .unwrap_or(false)
}

/// Playlist queue. Does not touch audio output; the player follows `current()`.
#[derive(Clone, Debug, Default)]
pub struct Queue {
    tracks: Vec<PathBuf>,
    current: Option<usize>,
}

impl Queue {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn tracks(&self) -> &[PathBuf] {
        &self.tracks
    }

    pub fn len(&self) -> usize {
        self.tracks.len()
    }

    pub fn is_empty(&self) -> bool {
        self.tracks.is_empty()
    }

    pub fn current_index(&self) -> Option<usize> {
        self.current
    }

    pub fn current(&self) -> Option<&PathBuf> {
        self.current.and_then(|i| self.tracks.get(i))
    }

    /// Adds a track unless it is already in the queue. Returns its index.
    pub fn push(&mut self, path: impl Into<PathBuf>) -> usize {
        let path = path.into();
        if let Some(i) = self.tracks.iter().position(|p| *p == path) {
            return i;
        }
        self.tracks.push(path);
        self.tracks.len() - 1
    }

    /// Removes the track at `index`, keeping the current selection on the same
    /// track if possible. Returns the removed path.
    pub fn remove(&mut self, index: usize) -> Option<PathBuf> {
        if index >= self.tracks.len() {
            return None;
        }
        let removed = self.tracks.remove(index);
        self.current = match self.current {
            Some(c) if c == index => {
                if self.tracks.is_empty() {
                    None
                } else {
                    Some(c.min(self.tracks.len() - 1))
                }
            }
            Some(c) if c > index => Some(c - 1),
            other => other,
        };
        Some(removed)
    }

    /// Selects the track at `index` (clamped to the queue). Returns the selected path.
    pub fn select(&mut self, index: usize) -> Option<&PathBuf> {
        if self.tracks.is_empty() {
            return None;
        }
        let index = index.min(self.tracks.len() - 1);
        self.current = Some(index);
        self.tracks.get(index)
    }

    /// Selects the next track. Returns `None` at the end of the queue.
    pub fn next_track(&mut self) -> Option<&PathBuf> {
        let next = match self.current {
            Some(i) if i + 1 < self.tracks.len() => i + 1,
            None if !self.tracks.is_empty() => 0,
            _ => return None,
        };
        self.select(next)
    }

    /// Selects the first track (used when playback wraps around the end).
    pub fn first(&mut self) -> Option<&PathBuf> {
        self.select(0)
    }

    /// Selects the previous track. Returns `None` if already at the start.
    pub fn prev_track(&mut self) -> Option<&PathBuf> {
        let prev = match self.current {
            Some(i) if i > 0 => i - 1,
            _ => return None,
        };
        self.select(prev)
    }

    /// Shuffles the track order in place (Fisher–Yates with a time-seeded
    /// xorshift) and keeps `current` pointing at the same track.
    pub fn shuffle(&mut self) {
        if self.tracks.len() < 2 {
            return;
        }
        let current = self.current().cloned();
        let mut seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0x1234_5678)
            .wrapping_add(self.tracks.len() as u64)
            .max(1);
        for i in (1..self.tracks.len()).rev() {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            let j = (seed % (i as u64 + 1)) as usize;
            self.tracks.swap(i, j);
        }
        self.current = current.and_then(|c| self.tracks.iter().position(|p| *p == c));
    }

    pub fn clear(&mut self) {
        self.tracks.clear();
        self.current = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn navigation_and_removal() {
        let mut q = Queue::new();
        q.push("/a.mp3");
        q.push("/b.ogg");
        assert_eq!(q.push("/a.mp3"), 0, "duplicates are not added");
        q.push("/c.flac");
        q.select(1);
        assert_eq!(q.next_track(), Some(&PathBuf::from("/c.flac")));
        assert_eq!(q.next_track(), None);
        assert_eq!(q.prev_track(), Some(&PathBuf::from("/b.ogg")));
        q.remove(0);
        assert_eq!(q.current(), Some(&PathBuf::from("/b.ogg")));
        assert_eq!(q.current_index(), Some(0));
        q.remove(1);
        q.remove(0);
        assert_eq!(q.current(), None);
        assert!(q.is_empty());
    }

    #[test]
    fn shuffle_keeps_tracks_and_selection() {
        let mut q = Queue::new();
        for i in 0..20 {
            q.push(format!("/track-{i}.mp3"));
        }
        q.select(7);
        let mut before: Vec<PathBuf> = q.tracks().to_vec();
        q.shuffle();
        let mut after: Vec<PathBuf> = q.tracks().to_vec();
        assert_eq!(q.current(), Some(&PathBuf::from("/track-7.mp3")));
        before.sort();
        after.sort();
        assert_eq!(before, after);
    }

    #[test]
    fn extensions() {
        assert!(is_supported_audio(Path::new("x.MP3")));
        assert!(is_supported_audio(Path::new("x.flac")));
        assert!(is_supported_audio(Path::new("x.MP4")));
        assert!(is_supported_audio(Path::new("x.m4a")));
        assert!(is_supported_audio(Path::new("x.WAV")));
        assert!(!is_supported_audio(Path::new("x.txt")));
        assert!(!is_supported_audio(Path::new("noext")));
    }
}

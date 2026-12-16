//! LRC parser and playback synchronisation.
//!
//! Supported syntax:
//! * line timestamps `[mm:ss.xxx]`, `[mm:ss.xx]`, `[mm:ss]`, `[hh:mm:ss.xxx]`,
//!   several per line are allowed (`[00:10.00][01:20.00]Chorus`);
//! * metadata tags `[ti:...]`, `[ar:...]`, `[al:...]`, `[by:...]`, `[offset:ms]`;
//! * enhanced (word-level) timestamps `[00:12.00]<00:12.00>Hello <00:12.40>world`.

/// A word inside a line with its time span (seconds from the start of the track).
#[derive(Clone, Debug, PartialEq)]
pub struct Word {
    pub start: f64,
    pub end: f64,
    pub text: String,
}

/// One timed lyric line.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    /// Start time in seconds.
    pub time: f64,
    /// Full line text.
    pub text: String,
    /// Word-level timings; empty when the file has no enhanced timestamps.
    pub words: Vec<Word>,
}

/// Parsed lyrics.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Lyrics {
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    /// `[offset:ms]` tag: positive values show lyrics later, negative earlier.
    pub offset_ms: i64,
    pub lines: Vec<Line>,
}

impl Lyrics {
    /// True when there are neither timed lines nor metadata.
    pub fn is_empty(&self) -> bool {
        self.lines.is_empty()
    }

    /// True when the lyrics contain timed lines.
    pub fn is_synced(&self) -> bool {
        !self.lines.is_empty()
    }

    /// True when at least one line has word-level timestamps.
    pub fn has_word_timings(&self) -> bool {
        self.lines.iter().any(|l| !l.words.is_empty())
    }

    /// Playback position corrected by the `[offset:...]` tag.
    fn adjusted(&self, position: f64) -> f64 {
        position - self.offset_ms as f64 / 1000.0
    }

    /// Index of the line active at `position` (seconds), if any line has
    /// started already.
    pub fn line_at(&self, position: f64) -> Option<usize> {
        let pos = self.adjusted(position);
        let idx = self.lines.partition_point(|l| l.time <= pos);
        if idx == 0 {
            None
        } else {
            Some(idx - 1)
        }
    }

    /// End time of the line: the start of the next line, or 8 seconds after
    /// the start for the last line.
    pub fn line_end(&self, index: usize) -> f64 {
        match self.lines.get(index) {
            None => 0.0,
            Some(line) => self
                .lines
                .get(index + 1)
                .map(|next| next.time)
                .unwrap_or(line.time + 8.0),
        }
    }

    /// Progress through the line (`0.0..=1.0`), used for plain-line karaoke.
    pub fn line_progress(&self, index: usize, position: f64) -> f32 {
        let Some(line) = self.lines.get(index) else {
            return 0.0;
        };
        let pos = self.adjusted(position);
        let end = self.line_end(index);
        if end <= line.time {
            return 1.0;
        }
        ((pos - line.time) / (end - line.time)).clamp(0.0, 1.0) as f32
    }

    /// Word-level progress inside a line: `(word_index, fraction_of_word)`.
    /// Returns `None` if the line has no word timings.
    pub fn word_progress(&self, index: usize, position: f64) -> Option<(usize, f32)> {
        let line = self.lines.get(index)?;
        if line.words.is_empty() {
            return None;
        }
        let pos = self.adjusted(position);
        let idx = line.words.partition_point(|w| w.start <= pos);
        let idx = idx.saturating_sub(1);
        let word = &line.words[idx];
        let span = (word.end - word.start).max(1e-6);
        let frac = ((pos - word.start) / span).clamp(0.0, 1.0) as f32;
        Some((idx, frac))
    }
}

/// Parses a single LRC timestamp body (`mm:ss`, `mm:ss.xxx`, `hh:mm:ss.xxx`)
/// into seconds.
fn parse_time(body: &str) -> Option<f64> {
    let parts: Vec<&str> = body.split(':').collect();
    if parts.len() != 2 && parts.len() != 3 {
        return None;
    }
    let mut total = 0.0_f64;
    for (i, part) in parts.iter().enumerate() {
        let part = part.trim();
        if part.is_empty() {
            return None;
        }
        let is_last = i + 1 == parts.len();
        if is_last {
            let secs: f64 = part.parse().ok()?;
            if !secs.is_finite() || secs < 0.0 || secs >= 60.0 {
                return None;
            }
            total = total * 60.0 + secs;
        } else {
            if !part.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            let v: f64 = part.parse().ok()?;
            total = total * 60.0 + v;
        }
    }
    Some(total)
}

/// One `[time]` or `[tag:value]` bracket at the start of the remaining input.
fn take_bracket(input: &str) -> Option<(&str, &str)> {
    let rest = input.strip_prefix('[')?;
    let end = rest.find(']')?;
    Some((&rest[..end], &rest[end + 1..]))
}

/// Parses enhanced word timestamps `<mm:ss.xx>text` from the line body.
/// `line_time` is used for the text before the first `<...>` tag.
fn parse_words(body: &str, line_time: f64) -> Vec<Word> {
    if !body.contains('<') {
        return Vec::new();
    }
    let mut words: Vec<Word> = Vec::new();
    let mut rest = body;
    let mut current_time = line_time;
    loop {
        let next_tag = rest.find('<');
        let (chunk, after) = match next_tag {
            Some(pos) => (&rest[..pos], &rest[pos..]),
            None => (rest, ""),
        };
        if !chunk.trim().is_empty() {
            words.push(Word {
                start: current_time,
                end: current_time,
                text: chunk.to_string(),
            });
        }
        if after.is_empty() {
            break;
        }
        let Some(close) = after.find('>') else {
            // A stray '<': keep the rest as plain text.
            if !after.trim().is_empty() {
                words.push(Word {
                    start: current_time,
                    end: current_time,
                    text: after.to_string(),
                });
            }
            break;
        };
        match parse_time(&after[1..close]) {
            Some(t) => current_time = t,
            None => {
                // Not a timestamp: treat the "<...>" text as content.
                let text_end = close + 1;
                let text = &after[..text_end];
                words.push(Word {
                    start: current_time,
                    end: current_time,
                    text: text.to_string(),
                });
                rest = &after[text_end..];
                continue;
            }
        }
        rest = &after[close + 1..];
    }
    words
}

/// Parses LRC text. Lines without timestamps are ignored as lyrics (they are
/// metadata or comments). Multiple timestamps per line duplicate the line.
pub fn parse_lrc(input: &str) -> Lyrics {
    let mut lyrics = Lyrics::default();
    let mut raw: Vec<(f64, String, Vec<Word>)> = Vec::new();

    for raw_line in input.lines() {
        let mut rest = raw_line.trim();
        let mut times: Vec<f64> = Vec::new();
        while let Some((body, after)) = take_bracket(rest) {
            if let Some(t) = parse_time(body) {
                times.push(t);
            } else if let Some((key, value)) = body.split_once(':') {
                let key = key.trim().to_ascii_lowercase();
                let value = value.trim();
                match key.as_str() {
                    "ti" => lyrics.title = Some(value.to_string()),
                    "ar" => lyrics.artist = Some(value.to_string()),
                    "al" => lyrics.album = Some(value.to_string()),
                    "offset" => lyrics.offset_ms = value.parse().unwrap_or(0),
                    _ => {}
                }
            } else {
                break;
            }
            rest = after;
        }
        if times.is_empty() {
            continue;
        }
        let body = rest.trim();
        if body.is_empty() {
            continue; // empty timed line (gap marker)
        }
        let first = times[0];
        let words = parse_words(body, first);
        for &t in &times {
            let shift = t - first;
            let shifted_words = words
                .iter()
                .map(|w| Word {
                    start: w.start + shift,
                    end: w.end + shift,
                    text: w.text.clone(),
                })
                .collect();
            raw.push((t, body.to_string(), shifted_words));
        }
    }

    raw.sort_by(|a, b| a.0.total_cmp(&b.0).then_with(|| a.1.cmp(&b.1)));

    let mut lines: Vec<Line> = raw
        .into_iter()
        .map(|(time, text, words)| Line { time, text, words })
        .collect();

    // Fill word end times: next word in the line, or next line start, or +8 s.
    for i in 0..lines.len() {
        let line_end = lines
            .get(i + 1)
            .map(|l| l.time)
            .unwrap_or(lines[i].time + 8.0);
        let word_count = lines[i].words.len();
        for w in 0..word_count {
            let start = lines[i].words[w].start;
            let end = if w + 1 < word_count {
                lines[i].words[w + 1].start.max(start)
            } else {
                line_end.max(start)
            };
            lines[i].words[w].end = end;
        }
    }
    lyrics.lines = lines;
    lyrics
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "\
[ti:Test Song]
[ar:Artist]
[al:Album]
[offset:-250]
[00:01.50]First line
[00:05.00][00:20.00]Chorus line
[00:10.123]Third line
[00:12.00]<00:12.00>Hello <00:12.50>big <00:13.00>world
not a timed line
";

    #[test]
    fn parses_metadata_and_timestamps() {
        let l = parse_lrc(SAMPLE);
        assert_eq!(l.title.as_deref(), Some("Test Song"));
        assert_eq!(l.artist.as_deref(), Some("Artist"));
        assert_eq!(l.album.as_deref(), Some("Album"));
        assert_eq!(l.offset_ms, -250);
        let times: Vec<f64> = l.lines.iter().map(|x| x.time).collect();
        assert_eq!(times, vec![1.5, 5.0, 10.123, 12.0, 20.0]);
        assert_eq!(l.lines[1].text, "Chorus line");
        assert_eq!(l.lines[4].text, "Chorus line");
    }

    #[test]
    fn line_lookup_respects_offset() {
        let l = parse_lrc(SAMPLE);
        // offset -250 ms → lyrics appear 0.25 s earlier.
        assert_eq!(l.line_at(0.0), None);
        assert_eq!(l.line_at(1.2), None);
        assert_eq!(l.line_at(1.3), Some(0));
        assert_eq!(l.line_at(4.8), Some(1));
        assert_eq!(l.line_at(9.9), Some(2));
        assert_eq!(l.line_at(19.8), Some(4));
        assert_eq!(l.line_at(100.0), Some(4));
    }

    #[test]
    fn word_timings_are_completed() {
        let l = parse_lrc(SAMPLE);
        let line = &l.lines[3];
        assert_eq!(line.words.len(), 3);
        assert_eq!(line.words[0].text, "Hello ");
        assert_eq!(line.words[0].start, 12.0);
        assert_eq!(line.words[0].end, 12.5);
        assert_eq!(line.words[1].end, 13.0);
        assert_eq!(line.words[2].end, 20.0, "last word ends with the line");
    }

    #[test]
    fn word_progress_is_computed() {
        let l = parse_lrc("[00:00.00]<00:00.00>ab <00:02.00>cd\n[00:04.00]next\n");
        let line = &l.lines[0];
        assert_eq!(line.words.len(), 2);
        let (idx, frac) = l.word_progress(0, 1.0).unwrap();
        assert_eq!(idx, 0);
        assert!((frac - 0.5).abs() < 1e-6, "{frac}");
        let (idx, frac) = l.word_progress(0, 2.5).unwrap();
        assert_eq!(idx, 1);
        assert!((frac - 0.25).abs() < 1e-3, "{frac}");
        // No word timings → None.
        let plain = parse_lrc("[00:00.00]plain\n");
        assert!(plain.word_progress(0, 1.0).is_none());
        assert!((plain.line_progress(0, 2.0) - 0.25).abs() < 1e-6);
    }

    #[test]
    fn plain_text_yields_no_lines() {
        let l = parse_lrc("just some text\nwithout timestamps");
        assert!(!l.is_synced());
        assert!(!l.has_word_timings());
        assert_eq!(l.line_at(10.0), None);
    }

    #[test]
    fn time_formats() {
        assert_eq!(parse_time("00:05"), Some(5.0));
        assert!((parse_time("01:02.50").unwrap() - 62.5).abs() < 1e-9);
        assert!((parse_time("1:00:00.5").unwrap() - 3600.5).abs() < 1e-9);
        assert_eq!(parse_time("1:75.00"), None);
        assert_eq!(parse_time("abc"), None);
        assert_eq!(parse_time("5"), None);
    }
}
